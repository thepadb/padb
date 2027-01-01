import type { Locator, Page } from '@playwright/test';
import { signInContributor } from './contributor-fixture';
import { expect, test } from './browser-errors';
import { expectAccessible } from './expectations';
import { heading, section, sheet } from './park-sheet';
import { addPark, deletePark, fixtureSql } from './seed';

async function editCountry(page: Page, name: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill(name);
    await page.getByRole('option', { name, exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

async function submitReview(page: Page, revision: string, action: 'accept' | 'reject') {
    const token = (await page.context().cookies()).find(cookie => cookie.name === 'XSRF-TOKEN');
    if (!token) throw new Error('Missing CSRF cookie');
    return page.request.post(`/revisions/${revision}/${action}`, {
        headers: { 'X-XSRF-TOKEN': decodeURIComponent(token.value) },
        form: {},
        maxRedirects: 0,
    });
}

function revisionFor(record: string, username: string) {
    return fixtureSql(
        `SELECT r.id FROM revisions r JOIN users u ON u.id = r.contributor_id
         WHERE r.record_id = :'record' AND u.username = :'username' ORDER BY r.id DESC LIMIT 1;`,
        { record, username },
    );
}

test('concurrent decisions apply or revert a Revision only once', async ({ page, browser, baseURL }) => {
    const guest = await browser.newPage({ baseURL });
    const { username } = await signInContributor(guest);
    const park = await addPark({ name: 'Concurrent Review Park', country: 'GB-ENG' });
    await guest.goto(`/parks/${park.id}`);
    await editCountry(guest, 'France');
    const revision = revisionFor(park.id, username);
    await signInContributor(page, 'moderator');

    const statuses = async (actions: ['accept' | 'reject', 'accept' | 'reject']) =>
        Promise.all(actions.map(async action => (await submitReview(page, revision, action)).status()));
    expect((await statuses(['accept', 'accept'])).sort()).toEqual([302, 409]);
    expect(await (await page.request.get(`/api/v1/parks/${park.id}`)).json()).toMatchObject({ country: 'FR' });
    expect((await statuses(['reject', 'reject'])).sort()).toEqual([302, 409]);
    expect(await (await page.request.get(`/api/v1/parks/${park.id}`)).json()).toMatchObject({ country: 'GB-ENG' });

    await guest.reload();
    await editCountry(guest, 'Ireland');
    const competing = revisionFor(park.id, username);
    const [accepted, rejected] = await Promise.all([
        submitReview(page, competing, 'accept'),
        submitReview(page, competing, 'reject'),
    ]);
    expect([302, 409]).toContain(accepted.status());
    expect(rejected.status()).toBe(302);
    expect(await (await page.request.get(`/api/v1/parks/${park.id}`)).json()).toMatchObject({ country: 'GB-ENG' });
    await guest.goto('/settings#your-revisions');
    await expect(
        sheet(guest)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: 'Rejected' }),
    ).toHaveCount(2);
    await guest.close();
});

test('an Admin Delete appears in Rejected without the erased payload', async ({ page }) => {
    const { username } = await signInContributor(page, 'admin');
    const name = `Erased Park Name ${username}`;
    await page.goto('/parks/new');
    const form = sheet(page).getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name').fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('France');
    await page.getByRole('option', { name: 'France', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(page).toHaveURL(/\/parks\/[\da-f-]+-erased-park-name-review-[\da-f]+$/);
    const park = fixtureSql("SELECT id FROM parks WHERE name = :'name';", { name });
    deletePark(park, username, 'Copyright');
    await page.goto('/review?tab=rejected');
    const card = sheet(page)
        .getByRole('listitem', { name: 'Deleted Park', exact: true })
        .filter({ has: page.getByRole('link', { name: username, exact: true }) })
        .filter({ hasText: 'Copyright' });
    await expect(card).toContainText('Reason: Copyright');
    await expect(card).not.toContainText(name);
    await expect(card.getByRole('region')).toHaveCount(0);
    await expect(card.getByRole('button')).toHaveCount(0);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(colorScheme, () => {
        test.use({ colorScheme });
        test('a new Contributor sees Pending saves and can withdraw them', async ({ page }) => {
            const park = await addPark({ name: 'Park awaiting review', country: 'GB-ENG' });
            const { username } = await signInContributor(page);
            await expect(
                page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' }),
            ).toHaveCount(0);
            await page.goto(`/parks/${park.id}`);
            await editCountry(page, 'Ireland');
            await expect(sheet(page).getByRole('status').filter({ hasText: 'Your edit to this Park' })).toBeVisible();
            await expect(sheet(page).getByRole('definition')).toHaveText('England');
            await editCountry(page, 'France');
            await expect(sheet(page).getByRole('status').filter({ hasText: 'Your 2 edits' })).toBeVisible();
            await expectAccessible(page);
            await page.goto('/settings');
            const revisions = sheet(page).getByRole('list', { name: 'Your Revisions' });
            await expect(revisions.getByRole('listitem')).toHaveCount(2);
            await page.setViewportSize({ width: 320, height: 800 });
            await expectAccessible(page);
            await expect(sheet(page).getByRole('combobox', { name: 'State' })).toHaveCount(0);
            if (colorScheme === 'light') {
                fixtureSql("UPDATE users SET terms_version = '2000-01-01' WHERE username = :'username';", {
                    username,
                });
            }
            await revisions.getByRole('button', { name: 'Withdraw' }).first().click();
            if (colorScheme === 'light') {
                const terms = page.getByRole('dialog', { name: 'The contributor terms have changed' });
                await expect(terms).toBeVisible();
                await terms.getByRole('button', { name: 'Accept and continue' }).click();
                await expect(terms).toBeHidden();
            }
            await expect(revisions.getByRole('listitem').first()).toContainText('Withdrawn.');
            await expect(revisions.getByRole('listitem').first()).toContainText('Rejected');
            await expect(revisions.getByRole('listitem').first()).toBeFocused();
            await expect(revisions.getByRole('listitem').last()).toContainText('Awaiting review');
        });
    });
}

test('Your Revisions retries a failed page and appends the next page with focus and an announcement', async ({
    page,
    browserErrors,
}) => {
    const { username } = await signInContributor(page);
    await page.goto('/settings');
    await expect(sheet(page).getByText('You haven’t made any edits yet.')).toBeVisible();
    const park = await addPark({ name: 'Revision Pages Park', country: 'GB-ENG' });
    fixtureSql(
        `INSERT INTO revisions (id, record_type, record_id, contributor_id, changes, schema_version, created_at, accepted_at)
         SELECT gen_random_uuid(), 'park', :'record', id, '{}', 1, now() - interval '5 years', now() - interval '5 years'
         FROM users CROSS JOIN generate_series(1, 101) WHERE username = :'username';`,
        { record: park.id, username },
    );
    await page.reload();
    const main = sheet(page);
    const items = main.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    const route = '**/settings/revisions?**';
    await expect(items).toHaveCount(50);
    await browserErrors.failRoute(page, route, 'aborted');
    await main.getByRole('button', { name: 'Load more' }).click();
    await expect(main.getByText('Your Revisions could not be loaded.')).toBeVisible();
    await expect(items).toHaveCount(50);
    await page.unroute(route);
    await main.getByRole('button', { name: 'Try again' }).click();
    await expect(items).toHaveCount(100);
    await expect(items.nth(50)).toBeFocused();
    await expect(main.getByRole('status').filter({ hasText: '50 more Revisions loaded.' })).toBeAttached();
    await expect(page).toHaveURL('/settings');
    await main.getByRole('button', { name: 'Load more' }).click();
    await expect(items).toHaveCount(101);
    await expect(items.nth(100)).toBeFocused();
    await expect(main.getByRole('button', { name: 'Load more' })).toHaveCount(0);
});

test('a Moderator compares and accepts a Pending creation, then removes it from Recent', async ({
    page,
    browser,
    baseURL,
}) => {
    const guest = await browser.newPage({ baseURL });
    const author = await signInContributor(guest);
    const name = `Reviewed Park ${crypto.randomUUID().slice(0, 8)}`;
    await guest.goto('/parks/new');
    const form = sheet(guest).getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name').fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('France');
    await guest.getByRole('option', { name: 'France', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(guest).toHaveURL('/settings?created=pending#your-revisions');
    await expect(sheet(guest).getByRole('status').filter({ hasText: 'Your new Park is awaiting review.' })).toHaveText(
        'Your new Park is awaiting review. It appears on PADB once it’s accepted.',
    );

    await signInContributor(page, 'moderator');
    await page.goto('/');
    await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' }).click();
    const card = sheet(page).getByRole('listitem', { name, exact: true });
    await expect(card.getByRole('link', { name: author.username })).toBeVisible();
    await expect(card.getByRole('region', { name: 'Country' })).toHaveText(/BeforeNoneProposedFranceCurrentNone/);
    await expectAccessible(page);
    await page.setViewportSize({ width: 320, height: 720 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await card.getByRole('button', { name: 'Accept', exact: true }).click();
    await expect(card).toHaveCount(0);
    await sheet(page).getByRole('tab', { name: 'Recent' }).click();
    const park = card.getByRole('link', { name });
    await expect(park).toBeVisible();
    const slug = await park.getAttribute('href');
    expect(slug).toBeTruthy();
    await expectAccessible(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await card.getByRole('button', { name: 'Reject' }).click();
    await card.getByRole('textbox', { name: 'Reason' }).fill('Duplicate');
    await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    // Kept on Recent, saying it's Rejected, until the tab changes
    await expect(card.getByRole('status').filter({ hasText: 'Rejected.' })).toHaveText('Rejected. Reason: Duplicate');
    await expect(card).toBeFocused();
    await expect(card.getByRole('button', { name: 'Reject' })).toHaveCount(0);
    await expectAccessible(page);
    await sheet(page).getByRole('tab', { name: 'Rejected' }).click();
    await expect(card).toContainText('Reason: Duplicate');
    await expect(card.getByRole('button')).toHaveCount(0);
    await expectAccessible(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await page.goto(slug ?? '/');
    await expect(sheet(page).getByRole('heading', { name: 'Park removed' })).toBeVisible();
    await guest.reload();
    await expect(sheet(guest).getByRole('list', { name: 'Your Revisions' })).toContainText('Duplicate');
    await guest.close();
});

async function editAreas(page: Page, edit: (form: Locator) => Promise<void>) {
    await section(page, 'Areas').getByRole('button', { name: 'Edit Areas' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Areas' });
    await edit(form);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

async function addArea(form: Locator, position: number, name: string) {
    await form.getByRole('button', { name: 'Add an Area' }).click();
    await form
        .getByRole('group', { name: `Area ${position}`, exact: true })
        .getByLabel('Name')
        .fill(name);
}

for (const colorScheme of ['light', 'dark'] as const) {
    test(`the review queue marks only the Areas changed since in ${colorScheme}`, async ({
        page,
        browser,
        baseURL,
    }) => {
        await page.emulateMedia({ colorScheme });
        const park = await addPark({ name: 'Park of Areas', country: 'GB-ENG', areas: [{ name: 'Pier' }] });
        const first = await browser.newPage({ baseURL });
        const second = await browser.newPage({ baseURL });
        const { username } = await signInContributor(first);
        await signInContributor(second);
        await first.goto(`/parks/${park.id}`);
        await editAreas(first, async form => {
            await form.getByRole('group', { name: 'Area 1', exact: true }).getByLabel('Name').fill('Harbour');
            await addArea(form, 2, 'Forbidden Valley');
        });
        await second.goto(`/parks/${park.id}`);
        await editAreas(second, form => addArea(form, 2, 'Dark Forest'));
        await editAreas(second, async form => {
            await form.getByRole('group', { name: 'Area 1', exact: true }).getByLabel('Name').fill('New Pier');
            await addArea(form, 2, 'Woodland');
        });

        await signInContributor(page, 'moderator');
        expect((await submitReview(page, revisionFor(park.id, username), 'accept')).status()).toBe(302);
        await page.goto('/review');
        const cards = sheet(page).getByRole('listitem', { name: park.name, exact: true });
        const applicable = cards.filter({ hasText: 'ProposedDark Forest' });
        await expect(applicable.getByRole('region', { name: 'Areas' })).toHaveText(
            'AreasAddedBeforeNoneProposedDark ForestCurrentForbidden Valley; Harbour',
        );
        await expect(cards.filter({ hasText: 'New Pier' }).getByRole('region', { name: 'Areas' })).toHaveText(
            'AreasChangedBeforePierProposedNew PierNowHarbour (changed since)'
                + 'AddedBeforeNoneProposedWoodlandCurrentForbidden Valley; Harbour',
        );
        await expectAccessible(page);
        await page.setViewportSize({ width: 320, height: 720 });
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);

        await applicable.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(applicable).toHaveCount(0);
        await cards.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(cards).toHaveCount(0);
        expect(await (await page.request.get(`/api/v1/parks/${park.id}`)).json()).toMatchObject({
            areas: [{ name: 'Dark Forest' }, { name: 'Forbidden Valley' }, { name: 'Harbour' }, { name: 'Woodland' }],
        });

        await sheet(page).getByRole('tab', { name: 'Recent' }).click();
        // Neither's Areas were changed by the other, nor by the rename that was skipped
        await Promise.all(
            ['AfterForbidden Valley', 'AfterDark Forest'].map(async added => {
                const card = cards.filter({ hasText: added });
                await expect(card).toBeVisible();
                await expect(card).not.toContainText('changed since');
            }),
        );
        await expectAccessible(page);

        await second.goto('/settings');
        await expect(
            sheet(second).getByRole('list', { name: 'Your Revisions' }).getByRole('listitem').first(),
        ).toContainText('Not applied, as it changed since: 1 Area.');
        await first.close();
        await second.close();
    });
}

test('a Moderator sees why a removed Ride Model prevents Accepting a Ride', async ({ page, browser, baseURL }) => {
    const suffix = crypto.randomUUID().slice(0, 8);
    const maker = `Foundry ${suffix}`;
    const model = `Model ${suffix}`;
    const ride = `Ride ${suffix}`;
    const park = await addPark({ name: `Park ${suffix}`, country: 'GB-ENG' });
    const moderator = await signInContributor(page, 'moderator');
    await page.goto('/manufacturers/new');
    const makerForm = sheet(page).getByRole('form', { name: 'New Manufacturer' });
    await makerForm.getByLabel('Name', { exact: true }).fill(maker);
    await makerForm.getByRole('button', { name: 'Save' }).click();
    await section(page, 'Ride Models').getByRole('link', { name: 'Add Ride Model' }).click();
    const modelForm = sheet(page).getByRole('form', { name: 'New Ride Model' });
    await modelForm.getByLabel('Name', { exact: true }).fill(model);
    await modelForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(model);
    const modelRevision = revisionFor(new URL(page.url()).pathname.split('/').pop() ?? '', moderator.username);

    const guest = await browser.newPage({ baseURL });
    try {
        await signInContributor(guest);
        await guest.goto(`/parks/${park.id}`);
        await section(guest, 'In this Park').getByRole('button', { name: 'Add', exact: true }).click();
        await guest.getByRole('menuitem', { name: 'Ride', exact: true }).click();
        const rideForm = sheet(guest).getByRole('form', { name: 'New Ride' });
        await rideForm.getByLabel('Name', { exact: true }).fill(ride);
        await rideForm.getByRole('combobox', { name: 'Ride Model' }).click();
        await guest.getByRole('option', { name: `${model} (${maker})`, exact: true }).click();
        await rideForm.getByRole('combobox', { name: 'Category' }).click();
        await guest.getByRole('option', { name: 'Roller Coaster', exact: true }).click();
        await rideForm.getByRole('button', { name: 'Save' }).click();
        await expect(guest).toHaveURL('/settings?created=ride#your-revisions');
    } finally {
        await guest.close();
    }

    const rejected = await submitReview(page, modelRevision, 'reject');
    expect(rejected.headers().location).toBe('/review?tab=recent');
    await page.goto('/review');
    const card = sheet(page).getByRole('listitem', { name: ride, exact: true });
    await card.getByRole('button', { name: 'Accept', exact: true }).click();
    await expect(card.getByRole('alert')).toHaveText(
        'Choose an existing Ride Model belonging to this Ride’s Manufacturer.',
    );
});

test('a Trusted Contributor can Reject, but not Accept, a Pending save', async ({ page, browser, baseURL }) => {
    const guest = await browser.newPage({ baseURL });
    await signInContributor(guest);
    const park = await addPark({ name: 'Unchanged Park', country: 'GB-ENG' });
    await guest.goto(`/parks/${park.id}`);
    await editCountry(guest, 'France');
    const { username } = await signInContributor(page, 'trusted_contributor');
    await page.goto('/review');
    const card = sheet(page).getByRole('listitem', { name: park.name, exact: true });
    await expect(card.getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await card.getByRole('button', { name: 'Reject' }).click();
    await card.getByRole('textbox', { name: 'Reason' }).fill('Wrong country');
    fixtureSql("UPDATE users SET terms_version = '2000-01-01' WHERE username = :'username';", { username });
    await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    const terms = page.getByRole('dialog', { name: 'The contributor terms have changed' });
    await expect(terms).toBeVisible();
    const retried = page.waitForResponse(
        response => response.request().method() === 'POST' && new URL(response.url()).pathname.endsWith('/reject'),
    );
    await terms.getByRole('button', { name: 'Accept and continue' }).click();
    expect((await retried).status()).toBe(302);
    await expect(terms).toBeHidden();
    await expect(card).toHaveCount(0);
    await guest.goto('/settings');
    await expect(sheet(guest).getByRole('list', { name: 'Your Revisions' })).toContainText('Wrong country');
    await guest.close();
});
