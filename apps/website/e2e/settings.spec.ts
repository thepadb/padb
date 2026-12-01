import type { Page } from '@playwright/test';
import {
    accountMenuButton,
    header,
    newClientAddress,
    newUsername,
    onboard,
    openAccountMenu,
    password,
    signIn,
    signOut,
    signUp,
} from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { linkEmailedTo, newEmail } from './mail';
import { expect, test } from './test';

// Settings: changing your username and password, and signing out everywhere. See ADR 0013

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const usernameForm = (page: Page) => page.getByRole('form', { name: 'Change username' });
const passwordForm = (page: Page) => page.getByRole('form', { name: 'Change password' });

/** Opens settings from the header's account menu. */
async function openSettings(page: Page) {
    await (await openAccountMenu(page)).getByRole('menuitem', { name: 'Settings' }).click();
    await expect(page.getByRole('menu')).toBeHidden();
    await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
    await expect(usernameForm(page).getByRole('button', { name: 'Change username' })).toBeVisible();
}

test("the account menu shows your avatar's initial, username and email, then Settings and Sign out", async ({
    page,
}) => {
    const email = newEmail();
    const username = newUsername();
    await onboard(page, email, username);
    // Every new username starts `someone_`
    await expect(accountMenuButton(page).getByText('S', { exact: true })).toBeVisible();
    const menu = await openAccountMenu(page);
    await expect(menu).toContainText(username);
    await expect(menu).toContainText(email);
    await expect(menu.getByRole('menuitem')).toHaveText(['Settings', 'Sign out']);
    await page.keyboard.press('Escape');
    await expect(menu).toBeHidden();
    await expect(accountMenuButton(page)).toBeFocused();
});

test('before onboarding, the account menu offers only Sign out', async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await expect(page.getByRole('heading', { level: 1, name: 'Welcome to PADB' })).toBeVisible();
    const menu = await openAccountMenu(page);
    await expect(menu).toContainText(email);
    await expect(menu.getByRole('menuitem')).toHaveText(['Sign out']);
});

test('settings shows your username, and changing it shows the new one', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await openSettings(page);
    await expectShell(page);
    const field = usernameForm(page).getByLabel('Username');
    await expect(field).toHaveValue(username);

    const renamed = newUsername().toUpperCase();
    await field.fill(renamed);
    await usernameForm(page).getByRole('button', { name: 'Change username' }).click();
    await expect(page.getByRole('main').getByRole('status')).toHaveText(`Your username is now ${renamed}.`);
    await page.reload();
    await expect(usernameForm(page).getByLabel('Username')).toHaveValue(renamed);
});

test('a broken or taken username is refused beside the field', async ({ page }) => {
    const taken = newUsername();
    await onboard(page, newEmail(), taken);
    await signOut(page);

    await onboard(page, newEmail());
    await openSettings(page);
    const form = usernameForm(page);
    const field = form.getByLabel('Username');
    const change = form.getByRole('button', { name: 'Change username' });

    await field.fill('ab');
    await change.click();
    await expect(field).toHaveAccessibleDescription(/ Use 3 to 30 characters\.$/);
    await field.fill('padb');
    await change.click();
    await expect(field).toHaveAccessibleDescription(/ That username is reserved\. Choose another\.$/);
    // Taken is known only to the API, so this one comes back from it; in another case it is still taken
    await field.fill(taken.toUpperCase());
    await change.click();
    await expect(field).toHaveAccessibleDescription(/ That username is taken\. Choose another\.$/);
});

test('changing your password: the new one signs in, the old one stops working', async ({ page }) => {
    const email = newEmail();
    await onboard(page, email);
    await openSettings(page);
    const form = passwordForm(page);
    await form.getByLabel('Current password').fill('not the password');
    await form.getByLabel('New password').fill('a brand new password');
    await form.getByRole('button', { name: 'Change password' }).click();
    await expect(form.getByRole('alert')).toHaveText("That isn't your current password.");

    await form.getByLabel('Current password').fill(password);
    await form.getByLabel('New password').fill('a brand new password');
    await form.getByRole('button', { name: 'Change password' }).click();
    await expect(page.getByRole('main').getByRole('status')).toHaveText('Your password has changed.');

    await signOut(page);
    await signIn(page, email);
    await expect(page.getByRole('alert')).toHaveText("That email and password don't match.");
    await signIn(page, email, 'a brand new password');
    await expect(header(page)).toContainText(`Signed in as ${email}`);
});

test('sign out everywhere ends every session, in other browsers too', async ({ page, browser }) => {
    const email = newEmail();
    await onboard(page, email);
    const elsewhere = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const other = await elsewhere.newPage();
    await signIn(other, email);
    await expect(header(other)).toContainText(`Signed in as ${email}`);

    await openSettings(page);
    await page.getByRole('button', { name: 'Sign out everywhere' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();

    await other.reload();
    await expect(header(other).getByRole('link', { name: 'Sign in' })).toBeVisible();
    await elsewhere.close();
});

test('signed out, settings sends you to sign in, then back', async ({ page }) => {
    const email = newEmail();
    await onboard(page, email);
    await signOut(page);
    await page.goto('/settings');
    await expect(page).toHaveURL(/\/sign-in\?redirect=%2Fsettings/);
    const form = page.getByRole('form', { name: 'Sign in' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(password);
    await form.getByRole('button', { name: 'Sign in' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
});

test('before onboarding, settings sends you to the welcome page', async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await expect(page.getByRole('heading', { level: 1, name: 'Welcome to PADB' })).toBeVisible();
    await page.goto('/settings');
    await expect(page).toHaveURL(/\/welcome\?redirect=%2Fsettings/);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`the open account menu passes axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await onboard(page, newEmail());
        await openAccountMenu(page);
        await expectAccessible(page);
    });

    test(`settings passes axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await onboard(page, newEmail());
        await openSettings(page);
        await expectAccessible(page);
    });
}

test.describe('on a phone', () => {
    test.use({ viewport: { width: 320, height: 640 }, hasTouch: true });

    test('settings never scrolls sideways, and its targets are 44px', async ({ page }) => {
        await onboard(page, newEmail());
        await page.goto('/settings');
        await expect(usernameForm(page).getByRole('button', { name: 'Change username' })).toBeVisible();
        const overflow = await page.evaluate(
            () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow).toBe(0);
        const buttons = [
            ...(await page.getByRole('main').getByRole('button').all()),
            accountMenuButton(page),
            ...(await (await openAccountMenu(page)).getByRole('menuitem').all()),
        ];
        const heights = await Promise.all(buttons.map(async button => (await button.boundingBox())?.height ?? 0));
        expect(heights.filter(height => height < 44)).toEqual([]);
    });
});
