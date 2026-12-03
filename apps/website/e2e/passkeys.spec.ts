import type { Page } from '@playwright/test';
import { header, newClientAddress, onboard, openAccountMenu, signOut } from './accounts';
import { expectAccessible } from './expectations';
import { newEmail } from './mail';
import { section } from './park-sheet';
import { expect, test } from './test';

// Passkeys: added and removed in settings, then used to sign in; never to sign up. See ADR 0013

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** Gives the browser a passkey authenticator of its own, which answers every request at once, as a person would. */
async function addVirtualAuthenticator(page: Page) {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('WebAuthn.enable');
    await cdp.send('WebAuthn.addVirtualAuthenticator', {
        options: {
            protocol: 'ctap2',
            transport: 'internal',
            hasResidentKey: true,
            hasUserVerification: true,
            isUserVerified: true,
            automaticPresenceSimulation: true,
        },
    });
}

const passkeyForm = (page: Page) => page.getByRole('form', { name: 'Add a passkey' });
const passkeyList = (page: Page) => page.getByRole('list', { name: 'Your passkeys' });

async function openSettings(page: Page) {
    await (await openAccountMenu(page)).getByRole('menuitem', { name: 'Settings' }).click();
    await expect(passkeyForm(page).getByRole('button', { name: 'Add a passkey' })).toBeVisible();
}

async function addPasskey(page: Page, name: string) {
    await openSettings(page);
    await expect(page.getByText('No passkeys yet.')).toBeVisible();
    await passkeyForm(page).getByLabel('Name').fill(name);
    const add = passkeyForm(page).getByRole('button', { name: 'Add a passkey' });
    await add.click();
    await expect(section(page, 'Passkeys').getByRole('status')).toHaveText(
        `${name} added. Use it next time you sign in.`,
    );
    // Faded while it sent, it fades back in; axe would measure its contrast halfway
    await expect(add).toHaveAttribute('aria-disabled', 'false');
    // Settled, not all: a transition cut short by a re-render rejects
    await add.evaluate(element => Promise.allSettled(element.getAnimations().map(animation => animation.finished)));
}

async function signInWithPasskey(page: Page) {
    await page.goto('/sign-in');
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
}

test('a passkey added in settings is listed, and signs you in', async ({ page }) => {
    await addVirtualAuthenticator(page);
    const email = newEmail();
    await onboard(page, email);
    await addPasskey(page, 'Work laptop');
    const added = passkeyList(page).getByRole('listitem');
    await expect(added).toHaveCount(1);
    await expect(added).toContainText('Work laptop');
    await expect(added).toContainText(/Added \d{1,2} [A-Z][a-z]+ \d{4}/);
    await expect(passkeyForm(page).getByLabel('Name')).toHaveValue('');

    await signOut(page);
    await signInWithPasskey(page);
    await expect(page).toHaveURL('/');
    await expect(header(page)).toContainText(`Signed in as ${email}`);
});

test('signing in with a passkey goes back where you were', async ({ page }) => {
    await addVirtualAuthenticator(page);
    await onboard(page, newEmail());
    await addPasskey(page, 'Phone');
    await signOut(page);
    await page.goto('/settings');
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
});

test('a removed passkey no longer signs you in', async ({ page }) => {
    await addVirtualAuthenticator(page);
    await onboard(page, newEmail());
    await addPasskey(page, 'Old phone');
    await passkeyList(page).getByRole('button', { name: 'Remove Old phone' }).click();
    await expect(section(page, 'Passkeys').getByRole('status')).toHaveText(
        'Old phone removed. It can no longer sign you in.',
    );
    await expect(page.getByText('No passkeys yet.')).toBeVisible();
    await expect(passkeyForm(page).getByRole('button', { name: 'Add a passkey' })).toBeFocused();

    // The device still holds it, so the browser still offers it
    await signOut(page);
    await signInWithPasskey(page);
    await expect(page.getByRole('alert')).toHaveText("That passkey isn't on any PADB account. Sign in another way.");
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
});

test('the same passkey cannot be added twice', async ({ page }) => {
    await addVirtualAuthenticator(page);
    await onboard(page, newEmail());
    await addPasskey(page, 'Laptop');
    await passkeyForm(page).getByRole('button', { name: 'Add a passkey' }).click();
    await expect(passkeyForm(page).getByRole('alert')).toHaveText('That passkey is already added.');
    await expect(passkeyList(page).getByRole('listitem')).toHaveCount(1);
});

test('sign-up offers no passkey, and none can be added without signing in', async ({ page }) => {
    await addVirtualAuthenticator(page);
    await page.goto('/sign-up');
    await expect(page.getByRole('form', { name: 'Sign up' }).getByRole('button', { name: 'Sign up' })).toBeVisible();
    await expect(page.getByText(/passkey/i)).toHaveCount(0);
    expect((await page.request.get('/api/auth/passkey/generate-register-options')).status()).toBe(401);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`settings with a passkey passes axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await addVirtualAuthenticator(page);
        await onboard(page, newEmail());
        await addPasskey(page, 'Work laptop');
        await expectAccessible(page);
    });
}
