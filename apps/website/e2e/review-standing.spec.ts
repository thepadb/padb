import type { Browser, Page } from '@playwright/test';
import { newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { section, sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Promoting and Demoting from a profile, which only Moderators and Admins see, as well as from the review page. See
// ADR 0013 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** A page in a browser of its own, signed in as a new Contributor, in review unless `passed`, with `role` if given. */
async function signedIn(browser: Browser, { passed = false, role }: { passed?: boolean; role?: string } = {}) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await (passed ? onboardPastReview : onboard)(page, newEmail(), username);
    if (role) await admin(['set-role', username, role]);
    return { page, username };
}

const moderation = (page: Page) => section(page, 'Moderation');

/** Opens `username`'s profile once it has hydrated, so any button would show by now. */
async function openProfile(page: Page, username: string) {
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
    await expect(page.getByRole('button', { name: /^Signed in as / })).toBeVisible();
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

test('a Moderator promotes a Contributor from their profile, whose next save goes live, then Demotes them, whose next is Pending', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Standing Park', country: 'GB' });
    const author = await signedIn(browser);
    const moderator = newUsername();
    await onboardPastReview(page, newEmail(), moderator);
    await admin(['set-role', moderator, 'moderator']);

    await openProfile(page, author.username);
    await expect(moderation(page)).toContainText('In review. Their saves are Pending until they pass.');
    await expect(moderation(page).getByRole('button', { name: /^Demote/ })).toHaveCount(0);
    await moderation(page)
        .getByRole('button', { name: `Promote ${author.username}` })
        .click();
    await expect(moderation(page).getByRole('status').filter({ hasText: 'passed review' })).toHaveText(
        `${author.username} has passed review. Their next save goes live; any Pending Revisions stay Pending.`,
    );
    await expect(moderation(page)).toContainText('Passed review. Their saves go live.');
    await expect(moderation(page).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
    await expectShell(page);
    await expectAccessible(page);

    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await expect(sheet(author.page).getByRole('definition')).toHaveText('Ireland');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toHaveCount(0);

    // Demote asks first; Cancel changes nothing, and gives focus back
    const demote = moderation(page).getByRole('button', { name: `Demote ${author.username}` });
    await demote.click();
    const dialog = page.getByRole('alertdialog', { name: `Demote ${author.username}?` });
    await expect(dialog).toContainText('Their saves are Pending from their next one');
    await dialog.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
    await expectAccessible(page);
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(demote).toBeFocused();
    await page.reload();
    await expect(moderation(page)).toContainText('Passed review. Their saves go live.');

    await demote.click();
    await dialog.getByRole('button', { name: 'Demote', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status').filter({ hasText: 'Demoted' })).toHaveText(
        `${author.username} is Demoted. Their next save will be Pending.`,
    );
    await expect(moderation(page)).toContainText('In review. Their saves are Pending until they pass.');
    await expect(moderation(page).getByRole('button', { name: `Promote ${author.username}` })).toBeVisible();
    await expectAccessible(page);

    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'fran');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();
    await expect(sheet(author.page).getByRole('definition')).toHaveText('Ireland');
    await author.page.context().close();
});

test('an Admin sees Promote on a profile in review, but not on their own; a reader and a Contributor see neither', async ({
    page,
    browser,
}) => {
    const newcomer = await signedIn(browser);
    const contributor = await signedIn(browser, { passed: true });
    const adminUser = await signedIn(browser, { passed: true, role: 'admin' });

    await openProfile(adminUser.page, newcomer.username);
    await expect(
        moderation(adminUser.page).getByRole('button', { name: `Promote ${newcomer.username}` }),
    ).toBeVisible();
    await openProfile(adminUser.page, contributor.username);
    await expect(
        moderation(adminUser.page).getByRole('button', { name: `Demote ${contributor.username}` }),
    ).toBeVisible();
    await openProfile(adminUser.page, adminUser.username);
    await expect(moderation(adminUser.page)).toContainText('Passed review.');
    await expect(moderation(adminUser.page).getByRole('button', { name: /^(Promote|Demote)/ })).toHaveCount(0);
    await adminUser.page.context().close();

    await openProfile(contributor.page, newcomer.username);
    await expect(moderation(contributor.page)).toHaveCount(0);
    await expect(contributor.page.getByRole('button', { name: /^(Promote|Demote)/ })).toHaveCount(0);
    await contributor.page.context().close();
    await newcomer.page.context().close();

    await page.goto(`/contributors/${contributor.username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: contributor.username })).toBeVisible();
    await expect(moderation(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^(Promote|Demote)/ })).toHaveCount(0);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('a profile’s Demote dialog passes axe', async ({ page, browser }) => {
            const target = await signedIn(browser, { passed: true });
            await target.page.context().close();
            const moderator = newUsername();
            await onboard(page, newEmail(), moderator);
            await admin(['set-role', moderator, 'moderator']);
            await openProfile(page, target.username);

            await moderation(page)
                .getByRole('button', { name: `Demote ${target.username}` })
                .click();
            const dialog = page.getByRole('alertdialog', { name: `Demote ${target.username}?` });
            await expect(dialog).toBeVisible();
            await dialog.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
            await expect(dialog.getByRole('button', { name: 'Demote', exact: true })).toBeInViewport({ ratio: 1 });
            await expectAccessible(page);
        });
    });
}
