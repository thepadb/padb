import type { Browser, Page } from '@playwright/test';
import { newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { section, sheet } from './park-sheet';
import { admin } from './seed';
import { expect, test } from './test';

// Roles: changed by an Admin from a profile, where only Admins see the role select; lowering one asks first. See ADR
// 0013 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** Today, as the site words a day. */
const today = () =>
    new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** A page in a browser of its own, signed in as a new Contributor past review, with `role` if given. */
async function signedIn(browser: Browser, role?: string) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    if (role) await admin(['set-role', username, role]);
    return { page, username };
}

/** A new Contributor, signed in elsewhere and then left, returning their username. */
async function someone(browser: Browser, role?: string) {
    const { page, username } = await signedIn(browser, role);
    await page.context().close();
    return username;
}

const moderation = (page: Page) => section(page, 'Moderation');
const roleSelect = (page: Page) => moderation(page).getByRole('combobox', { name: 'Role' });

/** Opens `username`'s profile once it has hydrated, so any select would show by now. */
async function openProfile(page: Page, username: string) {
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
    await expect(page.getByRole('button', { name: /^Signed in as / })).toBeVisible();
}

/** Picks `role` from the role select. */
async function choose(page: Page, role: string) {
    await roleSelect(page).click();
    await page.getByRole('listbox').getByRole('option', { name: role, exact: true }).click();
}

test('an Admin makes a Contributor a Moderator, who moderates from their next request, then back again', async ({
    page,
    browser,
}) => {
    const target = await signedIn(browser);
    const other = await someone(browser);
    const admin_ = newUsername();
    await onboardPastReview(page, newEmail(), admin_);
    await admin(['set-role', admin_, 'admin']);

    // As a Contributor, they see no Moderation on anyone's profile
    await openProfile(target.page, other);
    await expect(moderation(target.page)).toHaveCount(0);

    await openProfile(page, target.username);
    await expect(roleSelect(page)).toHaveText('Contributor');
    // Raising needs no confirming
    await choose(page, 'Moderator');
    await expect(page.getByRole('alertdialog')).toHaveCount(0);
    await expect(moderation(page).getByRole('status')).toHaveText(
        `${target.username} is now a Moderator. It takes effect from their next request.`,
    );
    await expect(roleSelect(page)).toHaveText('Moderator');
    await expect(sheet(page)).toContainText('Moderator. Joined');
    await expect(moderation(page)).toContainText(`Role changed on ${today()} by ${admin_}.`);
    await expect(moderation(page).getByRole('link', { name: admin_ })).toHaveAttribute(
        'href',
        `/contributors/${admin_}`,
    );
    await expectShell(page);
    await expectAccessible(page);

    // With no new sign-in
    await openProfile(target.page, other);
    await expect(moderation(target.page)).toContainText('Not banned.');
    await expect(moderation(target.page).getByRole('button', { name: `Ban ${other}`, exact: true })).toBeVisible();

    // Lowering asks first; Cancel changes nothing, and gives focus back
    await choose(page, 'Contributor');
    const dialog = page.getByRole('alertdialog', { name: `Make ${target.username} a Contributor?` });
    await expect(dialog).toContainText(
        'They can no longer Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts, from their next request.',
    );
    // The pointer stays where the option was, over Lower role, so axe would judge the shared Button's hover colour
    await page.mouse.move(0, 0);
    await expectAccessible(page);
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(roleSelect(page)).toBeFocused();
    await expect(roleSelect(page)).toHaveText('Moderator');
    await page.reload();
    await expect(roleSelect(page)).toHaveText('Moderator');

    await choose(page, 'Contributor');
    await dialog.getByRole('button', { name: 'Lower role' }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status')).toHaveText(
        `${target.username} is now a Contributor. It takes effect from their next request.`,
    );
    await expect(roleSelect(page)).toHaveText('Contributor');
    await expect(roleSelect(page)).toBeFocused();
    await expect(sheet(page)).not.toContainText('Moderator. Joined');

    await openProfile(target.page, other);
    await expect(moderation(target.page)).toHaveCount(0);
    await target.page.context().close();
});

test('a Moderator sees who changed a role but no role select, and an Admin none on their own profile', async ({
    page,
    browser,
}) => {
    const target = await someone(browser);
    await admin(['set-role', target, 'trusted_contributor']);
    const moderator = await signedIn(browser, 'moderator');

    await openProfile(moderator.page, target);
    // From the command line, so by the system Contributor
    await expect(moderation(moderator.page)).toContainText(`Role changed on ${today()} by system.`);
    await expect(moderation(moderator.page).getByRole('combobox')).toHaveCount(0);
    await expect(moderation(moderator.page).getByText('Role', { exact: true })).toHaveCount(0);
    await moderator.page.context().close();

    const admin_ = newUsername();
    await onboardPastReview(page, newEmail(), admin_);
    await admin(['set-role', admin_, 'admin']);
    await openProfile(page, admin_);
    await expect(moderation(page).getByRole('combobox')).toHaveCount(0);
    await openProfile(page, target);
    await expect(roleSelect(page)).toHaveText('Trusted Contributor');
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('a profile’s role select and its lowering dialog pass axe', async ({ page, browser }) => {
            const target = await someone(browser, 'admin');
            const admin_ = newUsername();
            await onboard(page, newEmail(), admin_);
            await admin(['set-role', admin_, 'admin']);
            await openProfile(page, target);

            await expect(roleSelect(page)).toHaveText('Admin');
            await expectAccessible(page);
            // Not while the list is open: Base UI's focus guards around it are focusable yet hidden, which axe flags
            await choose(page, 'Trusted Contributor');

            const dialog = page.getByRole('alertdialog', { name: `Make ${target} a Trusted Contributor?` });
            await expect(dialog).toBeVisible();
            await dialog.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
            await expect(dialog.getByRole('button', { name: 'Lower role' })).toBeInViewport({ ratio: 1 });
            await expectAccessible(page);
            await dialog.getByRole('button', { name: 'Cancel' }).click();
            await expectAccessible(page);
        });
    });
}
