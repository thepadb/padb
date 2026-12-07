import type { Browser, Page } from '@playwright/test';
import { newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { section, sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Bans: from the command line, or by a Moderator or Admin from a profile, which only they see. See ADR 0013 and
// docs/agents/design.md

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

/** Opens `username`'s profile once its buttons would show. */
async function openProfile(page: Page, username: string) {
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
}

/** Opens the country editor of `park`'s sheet and picks the first country matching `typed`, ready to save. */
async function startChangingCountry(page: Page, typed: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await sheet(page).getByRole('combobox', { name: 'New country' }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
    return form;
}

test('a Contributor banned while signed in is told so when they save, and saves again once unbanned', async ({
    page,
}) => {
    const park = await addPark({ name: 'Banned Park', country: 'GB' });
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await admin(['ban', username]);
    await page.goto(`/parks/${parkParam(park)}`);

    const form = await startChangingCountry(page, 'irel');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('alert')).toHaveText('Your account is banned from editing.');

    await admin(['unban', username]);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
});

test('a Moderator bans from a profile, after confirming, refusing the next save, then unbans', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Moderated Park', country: 'GB' });
    const target = await signedIn(browser);
    await target.page.goto(`/parks/${parkParam(park)}`);
    const form = await startChangingCountry(target.page, 'irel');

    const moderator = newUsername();
    await onboardPastReview(page, newEmail(), moderator);
    await admin(['set-role', moderator, 'moderator']);
    await openProfile(page, target.username);
    await expect(moderation(page)).toContainText('Not banned.');

    // Cancel bans no one, and gives focus back
    const ban = moderation(page).getByRole('button', { name: `Ban ${target.username}`, exact: true });
    await ban.click();
    const dialog = page.getByRole('alertdialog', { name: `Ban ${target.username}?` });
    await expect(dialog).toContainText('every save of theirs is refused');
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(ban).toBeFocused();
    await expect(moderation(page)).toContainText('Not banned.');

    await ban.click();
    await dialog.getByRole('button', { name: 'Ban', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status')).toHaveText(
        `${target.username} is banned. Their next save will be refused.`,
    );
    await expect(moderation(page)).toContainText(`Banned on ${today()} by ${moderator}.`);
    await expect(moderation(page).getByRole('link', { name: moderator })).toHaveAttribute(
        'href',
        `/contributors/${moderator}`,
    );
    await expect(ban).toBeHidden();
    await expectShell(page);
    await expectAccessible(page);

    // Their next save is refused, with no new sign-in
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('alert')).toHaveText('Your account is banned from editing.');

    await moderation(page)
        .getByRole('button', { name: `Unban ${target.username}` })
        .click();
    await expect(moderation(page).getByRole('status')).toHaveText(
        `${target.username} is no longer banned. Their next save will succeed.`,
    );
    await expect(moderation(page)).toContainText('Not banned.');
    await expect(ban).toBeVisible();

    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    await expect(sheet(target.page).getByRole('definition')).toHaveText('Ireland');
    await target.page.context().close();
});

test('a reader and a plain Contributor see no ban and no controls', async ({ page, browser }) => {
    const target = await someone(browser);
    await admin(['ban', target]);

    // Signed out
    await openProfile(page, target);
    await expect(moderation(page)).toHaveCount(0);
    await expect(sheet(page)).not.toContainText('Banned');
    await expect(sheet(page).getByRole('button', { name: /ban/i })).toHaveCount(0);

    for (const role of [undefined, 'trusted_contributor']) {
        // biome-ignore lint/performance/noAwaitInLoops: one signed-in browser at a time
        const viewer = await signedIn(browser, role);
        await openProfile(viewer.page, target);
        // Hydrated, so any button would show by now
        await expect(viewer.page.getByRole('button', { name: /^Signed in as / })).toBeVisible();
        await expect(moderation(viewer.page)).toHaveCount(0);
        await expect(sheet(viewer.page)).not.toContainText('Banned');
        await expect(sheet(viewer.page).getByRole('button', { name: /ban/i })).toHaveCount(0);
        await viewer.page.context().close();
    }
});

test('a Moderator sees a Moderator’s or Admin’s ban but can’t change it, nor their own', async ({ page, browser }) => {
    const admin_ = await someone(browser, 'admin');
    await admin(['ban', admin_]);
    const moderator = newUsername();
    await onboardPastReview(page, newEmail(), moderator);
    await admin(['set-role', moderator, 'moderator']);

    await openProfile(page, admin_);
    await expect(page.getByRole('button', { name: /^Signed in as / })).toBeVisible();
    // From the command line, so by the system Contributor
    await expect(moderation(page)).toContainText(`Banned on ${today()} by system.`);
    // Demote stays, as a Moderator may Demote anyone
    await expect(moderation(page).getByRole('button', { name: /ban/i })).toHaveCount(0);

    await openProfile(page, moderator);
    await expect(page.getByRole('button', { name: /^Signed in as / })).toBeVisible();
    await expect(moderation(page)).toContainText('Not banned.');
    await expect(moderation(page).getByRole('button')).toHaveCount(0);
});

test('an Admin bans a Moderator from their profile', async ({ page, browser }) => {
    const moderator = await someone(browser, 'moderator');
    const admin_ = newUsername();
    await onboardPastReview(page, newEmail(), admin_);
    await admin(['set-role', admin_, 'admin']);
    await openProfile(page, moderator);
    await moderation(page)
        .getByRole('button', { name: `Ban ${moderator}`, exact: true })
        .click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Ban', exact: true }).click();
    await expect(moderation(page)).toContainText(`Banned on ${today()} by ${admin_}.`);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('a profile’s Moderation and its Ban dialog pass axe', async ({ page, browser }) => {
            const target = await someone(browser);
            const moderator = newUsername();
            await onboard(page, newEmail(), moderator);
            await admin(['set-role', moderator, 'moderator']);
            await openProfile(page, target);
            await moderation(page)
                .getByRole('button', { name: `Ban ${target}`, exact: true })
                .click();
            const dialog = page.getByRole('alertdialog', { name: `Ban ${target}?` });
            await expect(dialog).toBeVisible();
            await dialog.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
            await expect(dialog.getByRole('button', { name: 'Ban', exact: true })).toBeInViewport({ ratio: 1 });
            await expectAccessible(page);
            await dialog.getByRole('button', { name: 'Cancel' }).click();
            await expectAccessible(page);
        });
    });
}
