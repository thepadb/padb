import type { Browser, Page } from '@playwright/test';
import { newClientAddress, newUsername, onboard, onboardPastReview, openAccountMenu } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Every Contributor has a public profile: their username, when they joined, their role if it's above Contributor, and
// their Revisions, each linking to its record. Usernames across the site link to it. See ADR 0013, ADR 0014 and
// docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** Revisions a profile shows before "Load more". */
const pageSize = 50;

const revisions = (page: Page) => sheet(page).getByRole('list', { name: 'Revisions' }).getByRole('listitem');

/** Today, as the site words a day. */
const today = () =>
    new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** A page in a browser of its own, signed in as a new Contributor, in review unless `pastReview`. */
async function contributor(browser: Browser, pastReview = false) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await (pastReview ? onboardPastReview : onboard)(page, newEmail(), username);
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

test('a profile shows the username, when they joined and their Revisions, each linking to its record', async ({
    page,
    browser,
}) => {
    const first = await addPark({ name: 'Profiled Park', country: 'GB' });
    const second = await addPark({ name: 'Second Profiled Park', country: 'GB' });
    const author = await contributor(browser, true);
    await author.page.goto(`/parks/${parkParam(first)}`);
    await changeCountry(author.page, 'irel');
    await author.page.goto(`/parks/${parkParam(second)}`);
    await changeCountry(author.page, 'fran');
    await author.page.context().close();

    // Anyone, signed out, reads it
    const response = await page.goto(`/contributors/${author.username}`);
    expect(response?.status()).toBe(200);
    await expect(page).toHaveTitle(`${author.username} - Parks & Attractions Database`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: author.username })).toBeVisible();
    await expect(sheet(page)).toContainText(`Joined ${today()}`);
    // A Contributor's role says nothing, as everyone who edits is one
    await expect(sheet(page)).not.toContainText('Contributor.');
    const listed = revisions(page);
    await expect(listed).toHaveCount(2);
    await expect(listed).toContainText([second.name, first.name]);
    await expect(listed).toContainText(Array(2).fill('Accepted'));
    await expect(listed).toContainText(Array(2).fill(`Saved ${today()}`));
    await expectShell(page);
    await expectAccessible(page);

    await listed.first().getByRole('link', { name: second.name }).click();
    await expect(page).toHaveURL(`/parks/${parkParam(second)}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: second.name })).toBeVisible();
});

test('"Load more" brings a profile’s next page of Revisions', async ({ page }) => {
    // The system Contributor adds every seeded Park, so has more than a page of Revisions once these are added
    await Promise.all(
        Array.from({ length: pageSize + 1 }, () => addPark({ name: 'Paged Profile Park', country: 'GB' })),
    );
    await page.goto('/contributors/system');
    const listed = revisions(page);
    await expect(listed).toHaveCount(pageSize);
    // Other tests add Parks as the system Contributor too, so there may be more than two pages: press until the last
    const loadMore = sheet(page).getByRole('button', { name: 'Load more' });
    let shown = pageSize;
    while (true) {
        // biome-ignore lint/performance/noAwaitInLoops: each page follows the one before it
        await loadMore.click();
        await expect(listed).not.toHaveCount(shown);
        if (!(await loadMore.isVisible())) break;
        shown = await listed.count();
    }
    await expect(sheet(page).getByRole('status')).toHaveText(/^\d+ more Revisions? loaded\.$/);
    // As the button goes, focus moves to the first Revision the last page brought, which links to its record
    await expect(listed.nth(shown)).toBeFocused();
    await listed.nth(shown).getByRole('link').first().click();
    await expect(page).toHaveURL(/\/parks\//);
});

test('a profile names a role above Contributor', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await admin(['set-role', username, 'moderator']);
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page)).toContainText(`Moderator. Joined ${today()}`);
    await expect(revisions(page)).toHaveCount(0);
    await expect(sheet(page)).toContainText('No Revisions yet.');
});

test('an unknown username shows the not found page', async ({ page }) => {
    const response = await page.goto(`/contributors/${newUsername()}`);
    expect(response?.status()).toBe(404);
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'Not found' })).toBeVisible();
});

test('authors in a Park’s history link to their profiles', async ({ page, browser }) => {
    const park = await addPark({ name: 'Linked History Park', country: 'GB' });
    const author = await contributor(browser, true);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await author.page.context().close();

    await page.goto(`/parks/${parkParam(park)}`);
    await revisions(page).first().getByRole('link', { name: author.username }).click();
    await expect(page).toHaveURL(`/contributors/${author.username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: author.username })).toBeVisible();
    // The system Contributor, who added the Park, has a profile too
    await page.goBack();
    await revisions(page).last().getByRole('link', { name: 'system' }).click();
    await expect(page).toHaveURL('/contributors/system');
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'system' })).toBeVisible();
});

test('usernames in the review queue link to their profiles', async ({ page, browser }) => {
    const park = await addPark({ name: 'Queued Link Park', country: 'GB' });
    const author = await contributor(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await author.page.context().close();

    const reviewer = newUsername();
    await onboardPastReview(page, newEmail(), reviewer);
    await admin(['set-role', reviewer, 'trusted_contributor']);
    await page.goto('/review');
    const pending = sheet(page)
        .getByRole('list', { name: 'Pending Revisions' })
        .getByRole('listitem', { name: park.name });
    await pending.getByRole('button', { name: 'Reject' }).click();
    await pending.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(pending.getByRole('status')).toContainText('Rejected.');

    // On Rejected, loaded afresh once something is Rejected, who saved it and who Rejected it link to their profiles
    await sheet(page).getByRole('tab', { name: 'Rejected' }).click();
    await expect(sheet(page).getByRole('tab', { name: 'Rejected', selected: true })).toBeVisible();
    const rejected = sheet(page)
        .getByRole('list', { name: 'Rejected Revisions' })
        .getByRole('listitem', { name: park.name });
    await expect(rejected.getByRole('link', { name: reviewer })).toHaveAttribute('href', `/contributors/${reviewer}`);
    await rejected.getByRole('link', { name: author.username }).click();
    await expect(page).toHaveURL(`/contributors/${author.username}`);
    await expect(revisions(page).first()).toContainText('Rejected');
});

test('Your Revisions links to your own profile', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await page.goto('/settings');
    await sheet(page).getByRole('link', { name: 'your profile' }).click();
    await expect(page).toHaveURL(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
});

test('the account menu links to your own profile', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await (await openAccountMenu(page)).getByRole('menuitem', { name: 'Your profile' }).click();
    await expect(page.getByRole('menu')).toBeHidden();
    await expect(page).toHaveURL(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('a profile with a role and Revisions passes axe', async ({ page, browser }) => {
            const park = await addPark({ name: 'Narrow Profiled Park', country: 'GB' });
            const author = await contributor(browser, true);
            await author.page.goto(`/parks/${parkParam(park)}`);
            await changeCountry(author.page, 'irel');
            await author.page.context().close();
            await admin(['set-role', author.username, 'trusted_contributor']);
            await page.goto(`/contributors/${author.username}`);
            await expect(sheet(page)).toContainText('Trusted Contributor.');
            await expect(revisions(page)).toHaveCount(1);
            await expectAccessible(page);
        });

        test('the account menu with Your profile passes axe', async ({ page }) => {
            await onboard(page, newEmail(), newUsername());
            const menu = await openAccountMenu(page);
            await expect(menu.getByRole('menuitem', { name: 'Your profile' })).toBeInViewport({ ratio: 1 });
            await expectAccessible(page);
        });
    });
}
