import type { Browser, Page } from '@playwright/test';
import { header, newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Reviewing Pending Revisions on /review: linked for Trusted Contributors and above, Accept for Moderators and Admins.
// See ADR 0012, ADR 0013 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const reviewLink = (page: Page) =>
    header(page).getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' });
const pending = (page: Page) => sheet(page).getByRole('list', { name: 'Pending Revisions' });
/** The Pending Revision of the record named `name`. */
const revisionOf = (page: Page, name: string) => pending(page).getByRole('listitem', { name });

/** Onboards on `page` with `role`, past review, returning the username. */
async function onboardAs(page: Page, role: 'trusted_contributor' | 'moderator') {
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await admin(['set-role', username, role]);
    return username;
}

/** A page in a browser of its own, signed in as a new Contributor in review, so their saves are Pending. */
async function newcomer(browser: Browser) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await onboard(page, newEmail(), username);
    return { page, username };
}

/** Changes the sheet's country to the first matching `typed`, and saves. */
async function changeCountry(page: Page, typed: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

/** Creates a Park named `name` in France from /parks/new. */
async function createPark(page: Page, name: string) {
    await page.goto('/parks/new');
    const form = page.getByRole('form', { name: 'New Park' });
    // Shown once hydrated, before which the country can't be chosen
    await expect(form.getByRole('button', { name: 'Save' })).toBeVisible();
    await form.getByLabel('Name').fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('fran');
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
}

test('Review is linked only for Trusted Contributors and above, who see Pending Revisions without Accept', async ({
    page,
}) => {
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await expect(reviewLink(page)).toHaveCount(0);
    await page.goto('/review');
    await expect(page).toHaveURL('/');

    await admin(['set-role', username, 'trusted_contributor']);
    await page.reload();
    await reviewLink(page).click();
    await expect(page).toHaveURL('/review');
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'Review' })).toBeVisible();
    await expect(sheet(page).getByRole('tab', { name: 'Pending', selected: true })).toBeVisible();
    await expectShell(page);
    await expect(sheet(page).getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await expect(sheet(page).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
});

test('a Moderator sees an edit before, proposed and now, and Accepts it, skipping a field changed since', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Reviewed Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    await expect(revision).toContainText(`By ${author.username} (0 Accepted, 0 Rejected)`);
    const country = revision.getByRole('region', { name: 'Country' });
    await expect(country).toContainText('BeforeUnited Kingdom');
    await expect(country).toContainText('ProposedIreland');
    await expect(country).toContainText('CurrentUnited Kingdom');
    await expectAccessible(page);

    // Since: the Moderator changes the country themselves, so the Revision's is Superseded
    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'fran');
    await page.goto('/review');
    await expect(revision.getByRole('region', { name: 'Country' })).toContainText('France(changed since');
    // Its only change, so Accepting applies nothing, but still counts for its Contributor
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveAccessibleDescription(
        `Every change here has been changed since, so Accepting applies nothing. It still counts towards ${author.username} passing review.`,
    );
    await revision.getByRole('button', { name: 'Accept' }).click();
    await expect(revision.getByRole('status')).toHaveText('Accepted. Not applied, as it changed since: Country.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await expectAccessible(page);

    await page.goto('/review');
    await expect(revisionOf(page, park.name)).toHaveCount(0);
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    await expect(mine).toContainText('Accepted');
    await expect(mine).toContainText('Not applied, as it changed since: Country.');
    await author.page.context().close();
});

test('Accepting a new Park makes it public', async ({ page, browser }) => {
    const author = await newcomer(browser);
    const name = `Accepted Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(author.page, name);
    await expect(author.page).toHaveURL('/settings?created=pending#your-revisions');

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, name);
    await expect(revision).toContainText('New Park');
    await expect(revision.getByRole('region', { name: 'Name', exact: true })).toContainText(
        `BeforeNoneProposed${name}CurrentNone yet`,
    );
    await revision.getByRole('button', { name: 'Accept' }).click();
    await expect(revision.getByRole('status')).toHaveText('Accepted.');

    // Its name now links to its page
    await revision.getByRole('link', { name }).click();
    await expect(sheet(page).getByRole('heading', { level: 1, name })).toBeVisible();
    await author.page.reload();
    await expect(author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem')).toContainText(
        'Accepted',
    );
    await author.page.context().close();
});

test('a Trusted Contributor Rejects a Pending Revision with a reason, which its author sees', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Rejected Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');

    await onboardAs(page, 'trusted_contributor');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await revision.getByRole('button', { name: 'Reject' }).click();
    const form = revision.getByRole('form', { name: 'Reject' });
    const reason = form.getByRole('textbox', { name: 'Reason' });
    await expect(reason).toBeFocused();
    await expect(reason).toHaveAccessibleDescription(`Optional. ${author.username} and anyone else can read it.`);
    await expectAccessible(page);

    // Cancel leaves it as it was, focus back on Reject
    await form.getByRole('button', { name: 'Cancel' }).click();
    await expect(form).toHaveCount(0);
    await expect(revision.getByRole('button', { name: 'Reject' })).toBeFocused();

    await revision.getByRole('button', { name: 'Reject' }).click();
    await form.getByRole('textbox', { name: 'Reason' }).fill('Alton Towers is in England.');
    await form.getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status')).toHaveText('Rejected.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveCount(0);
    await expectAccessible(page);

    await page.goto('/review');
    await expect(revisionOf(page, park.name)).toHaveCount(0);
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    await expect(mine).toContainText('Rejected');
    await expect(mine).toContainText('Reason: Alton Towers is in England.');
    await author.page.context().close();
});

test('a Moderator can’t Accept their own Revision, but can Withdraw it', async ({ page }) => {
    const username = newUsername();
    // Still in review, so their saves are Pending
    await onboard(page, newEmail(), username);
    await admin(['set-role', username, 'moderator']);
    const name = `Own Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(page, name);
    await page.goto('/review');
    await expect(revisionOf(page, name)).toBeVisible();
    await expect(revisionOf(page, name).getByRole('button', { name: 'Accept' })).toHaveCount(0);
    // Their own, so it's Withdrawn, never Rejected
    const revision = revisionOf(page, name);
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveCount(0);
    await revision.getByRole('button', { name: 'Withdraw' }).click();
    await expect(revision.getByRole('status')).toHaveText('Withdrawn.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Withdraw' })).toHaveCount(0);
    await expectAccessible(page);
});

test('a Moderator promotes a Contributor, whose Pending Revisions stay Pending while their next save goes live', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Promotion Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    const created = `Promoted Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(author.page, created);
    await expect(author.page).toHaveURL('/settings?created=pending#your-revisions');

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    const promote = revision.getByRole('button', { name: `Promote ${author.username}` });
    await expect(revisionOf(page, created).getByRole('button', { name: `Promote ${author.username}` })).toBeVisible();
    await promote.click();

    await expect(revision.getByRole('status').filter({ hasText: 'passed review' })).toHaveText(
        `${author.username} has passed review. Their next save goes live; these Revisions stay Pending.`,
    );
    await expect(revision).toBeFocused();
    await expect(promote).toHaveCount(0);
    // Promoted once, so offered on none of their Revisions
    await expect(revisionOf(page, created).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
    await expectAccessible(page);

    await page.reload();
    await expect(revisionOf(page, park.name)).toBeVisible();
    await expect(revisionOf(page, created)).toBeVisible();
    await expect(sheet(page).getByRole('button', { name: `Promote ${author.username}` })).toHaveCount(0);

    // Their next save goes live, while their earlier one still awaits review
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'fran');
    await expect(sheet(author.page)).toContainText('France');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();
    await author.page.context().close();
});

test('a Moderator isn’t offered Promote on their own Revision', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await admin(['set-role', username, 'moderator']);
    const name = `Own Promotion Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(page, name);
    await page.goto('/review');
    await expect(revisionOf(page, name)).toBeVisible();
    await expect(revisionOf(page, name).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 }, hasTouch: true });

        test('the Pending tab passes axe and never scrolls sideways', async ({ page, browser }) => {
            const park = await addPark({
                name: 'Narrow Reviewed Park',
                country: 'GB',
                status_history: [{ status: 'operating', began: '1980' }],
            });
            const author = await newcomer(browser);
            await author.page.goto(`/parks/${parkParam(park)}`);
            await changeCountry(author.page, 'irel');
            await author.page.context().close();

            await onboardAs(page, 'moderator');
            await page.goto('/review');
            await expect(
                page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' }),
            ).toBeVisible();
            await expect(revisionOf(page, park.name)).toBeVisible();
            await expectAccessible(page);
            const scrollable = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
            expect(scrollable).toBe(false);
        });
    });
}
