import { randomUUID } from 'node:crypto';
import type { Page } from '@playwright/test';
import { password, setUniqueClientIp } from './account';
import { expect, test } from './browser-errors';
import { expectAccessible, shown } from './expectations';

async function register(page: Page) {
    const email = `reader@${randomUUID()}.example`;
    await setUniqueClientIp(page);
    await page.goto('/sign-up');
    await page.getByLabel('Email address').fill(email);
    await page.getByRole('button', { name: 'Sign up' }).click();
    await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
    const mailpit = `http://127.0.0.1:${process.env.MAILPIT_PORT ?? '8025'}`;
    let link: string | undefined;
    await expect
        .poll(async () => {
            const search = await page.request.get(`${mailpit}/api/v1/search`, { params: { query: `to:${email}` } });
            const { messages } = (await search.json()) as { messages: Array<{ ID: string }> };
            if (messages[0]) {
                const response = await page.request.get(`${mailpit}/api/v1/message/${messages[0].ID}`);
                const { Text } = (await response.json()) as { Text: string };
                link = Text.split(/\r?\n/).find(line => line.startsWith('http'));
            }
            return link;
        })
        .toBeTruthy();
    if (!link) throw new Error('Expected a verification link');
    await page.goto(link);
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
    return email;
}

async function onboard(page: Page) {
    const email = await register(page);
    const username = `Reader-${randomUUID().slice(0, 8)}`;
    await page.getByLabel('Username').fill(username);
    await page.getByLabel('New password').fill(password);
    await page.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await page.getByRole('button', { name: 'Finish onboarding' }).click();
    await expect(page).toHaveURL('/');
    return { email, username };
}

async function signIn(page: Page, email: string, secret = password) {
    await page.getByLabel('Email address').fill(email);
    await page.getByLabel('Password', { exact: true }).fill(secret);
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
}

async function signOut(page: Page, email: string) {
    await page.getByRole('button', { name: `Signed in as ${email}` }).click();
    await page.getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(page.getByRole('link', { name: 'Sign in' })).toBeVisible();
}

async function openDeleteDialog(page: Page) {
    await page.getByRole('button', { name: 'Delete account' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Delete your account?' });
    await expect(dialog).toContainText("Any edits you've made stay published");
    return dialog;
}

async function addAuthenticator(page: Page) {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('WebAuthn.enable', { enableUI: false });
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

test('autofill makes 20 successful options requests from one address in a minute', async ({ page }) => {
    const started = Date.now();
    for (let i = 0; i < 20; i++) {
        const options = page.waitForResponse(
            response => new URL(response.url()).pathname === '/passkeys/login/options',
        );
        // biome-ignore lint/performance/noAwaitInLoops: Each request must come from a separate navigation in the same tab.
        const [document, response] = await Promise.all([page.goto('/sign-in'), options]);
        expect(document?.status()).toBe(200);
        expect(response.status()).toBe(200);
    }
    expect(Date.now() - started).toBeLessThan(60_000);
});

test('unsupported autofill only shows an error after a manual attempt', async ({ page }) => {
    await page.addInitScript(() => {
        Object.defineProperty(PublicKeyCredential, 'isConditionalMediationAvailable', {
            value: async () => true,
        });
        const attempts = { count: 0 };
        Object.defineProperty(window, 'passkeyAttempts', { value: attempts });
        Object.defineProperty(navigator.credentials, 'get', {
            value: async () => {
                attempts.count++;
                throw new DOMException('No authenticator supports resident credentials', 'NotSupportedError');
            },
        });
    });
    await page.goto('/sign-in');
    await expect.poll(() => page.evaluate(() => Reflect.get(window, 'passkeyAttempts').count)).toBe(1);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expect(page.getByRole('alert')).toHaveText("You weren't signed in. Try again, or sign in another way.");
});

test('passkeys can be added, listed, used for autofill and removed', async ({ browserErrors, page }) => {
    await addAuthenticator(page);
    const { email } = await onboard(page);
    await page.goto('/settings');
    await page.getByLabel('Name', { exact: true }).fill('Work laptop');
    const add = page.getByRole('button', { name: 'Add a passkey' });
    await add.click();
    const list = page.getByRole('list', { name: 'Your passkeys' });
    await expect(list.getByRole('listitem')).toHaveCount(1);
    await expect(list).toContainText(/Added \d{1,2} [A-Z][a-z]+ \d{4}/);
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.reload();
    await expect(list).toContainText(/Added \d{1,2} [A-Z][a-z]+ \d{4}/);
    await expectAccessible(page);
    await add.click();
    await expect(page.getByRole('alert')).toHaveText('That passkey is already added.');
    await expect(list.getByRole('listitem')).toHaveCount(1);

    await signOut(page, email);
    const autofill = page.waitForResponse(response => new URL(response.url()).pathname === '/passkeys/login');
    await page.goto('/settings');
    expect((await autofill).status()).toBe(200);
    await expect(page).toHaveURL('/settings');
    await expect(list).toContainText('Work laptop');
    await list.getByRole('button', { name: 'Remove Work laptop' }).click();
    await expect(page.getByText('No passkeys yet.')).toBeVisible();
    await expect(add).toBeFocused();
    await signOut(page, email);
    // The virtual authenticator still offers the removed credential to autofill.
    browserErrors.allow('/passkeys/login', 422);
    await page.goto('/sign-in');
    // Manually attempting the removed credential also returns 422.
    browserErrors.allow('/passkeys/login', 422);
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expect(page.getByRole('alert')).toHaveText("That passkey isn't on any PADB account. Sign in another way.");
});

test('sign-up does not offer passkeys, and a guest cannot register one', async ({ page }) => {
    await page.goto('/sign-up');
    await expect(page.getByText(/passkey/i)).toHaveCount(0);
    expect((await page.request.get('/user/passkeys/options')).status()).toBe(401);
});

test('settings returns a guest after sign-in and shows and changes their username', async ({ page }) => {
    const { email, username } = await onboard(page);
    await signOut(page, email);
    await page.goto('/settings');
    await expect(page).toHaveURL(/\/sign-in\?redirect=%2Fsettings/);
    await signIn(page, email);
    await expect(page).toHaveURL('/settings');
    const field = page.getByLabel('Username', { exact: true });
    await expect(field).toHaveValue(username);
    await field.fill('ab');
    await page.getByRole('button', { name: 'Change username' }).click();
    await expect(field).toHaveAccessibleDescription('Use 3 to 30 characters.');
    await field.fill(username.toLowerCase());
    await page.getByRole('button', { name: 'Change username' }).click();
    await expect(page.getByRole('form', { name: 'Change username' }).getByRole('status')).toHaveText(
        'Your username has changed.',
    );
    await page.reload();
    await expect(field).toHaveValue(username.toLowerCase());
});

test('new password signs in and the old one no longer works', async ({ page }) => {
    const { email } = await onboard(page);
    await page.goto('/settings');
    const newPassword = 'a different long password';
    await page.getByLabel('Current password').fill('wrong');
    await page.getByLabel('New password').fill(newPassword);
    await page.getByRole('button', { name: 'Change password' }).click();
    await expect(page.getByRole('alert')).toHaveText("That isn't your current password.");
    await page.getByLabel('Current password').fill(password);
    await page.getByLabel('New password').fill(newPassword);
    await page.getByRole('button', { name: 'Change password' }).click();
    await expect(page.getByRole('form', { name: 'Change password' }).getByRole('status')).toHaveText(
        'Your password has changed.',
    );
    await signOut(page, email);
    await page.goto('/sign-in');
    await signIn(page, email);
    await expect(page.getByRole('form', { name: 'Sign in' }).getByRole('alert')).toHaveText(
        'The email or password is wrong.',
    );
    await signIn(page, email, newPassword);
    await expect(page).toHaveURL('/');
});

for (const action of ['Sign out everywhere', 'Delete account'] as const) {
    test(`${action} ends sessions in both browsers`, async ({ page, browser }) => {
        const { email } = await onboard(page);
        const context = await browser.newContext();
        try {
            const other = await context.newPage();
            await other.goto('/sign-in');
            await signIn(other, email);
            await expect(other).toHaveURL('/');
            await page.goto('/settings');
            if (action === 'Delete account') {
                const dialog = await openDeleteDialog(page);
                await dialog.getByRole('button', { name: 'Cancel' }).click();
                await expect(dialog).toBeHidden();
                await expect(page).toHaveURL('/settings');
                await (await openDeleteDialog(page)).getByRole('button', { name: action }).click();
            } else {
                await page.getByRole('button', { name: action }).click();
            }
            await expect(page).toHaveURL('/');
            await expect(page.getByRole('link', { name: 'Sign in' })).toBeVisible();
            await other.reload();
            await expect(other.getByRole('link', { name: 'Sign in' })).toBeVisible();
        } finally {
            await context.close();
        }
    });
}

test('before Onboarding, settings sends you to Welcome, where you can delete your account', async ({ page }) => {
    await register(page);
    await page.goto('/settings');
    await expect(page).toHaveURL(/\/welcome\?redirect=%2Fsettings/);
    await expect(page.getByLabel('New password')).toHaveValue('');
    await expect(page.getByRole('button', { name: 'Finish onboarding' })).toBeDisabled();
    await (await openDeleteDialog(page)).getByRole('button', { name: 'Delete account' }).click();
    await expect(page).toHaveURL('/');
    await expect(page.getByRole('link', { name: 'Sign in' })).toBeVisible();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`settings and the delete dialog pass axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        const { email, username } = await onboard(page);
        await page.goto('/settings');
        await page.getByRole('button', { name: `Signed in as ${email}` }).click();
        await expect(page.getByRole('menu').getByText(username)).toBeVisible();
        await shown(page.getByRole('menu'));
        await expectAccessible(page);
        await page.keyboard.press('Escape');
        await expect(page.locator('[data-slot="dropdown-menu-content"]')).toHaveCount(0);
        await expectAccessible(page);
        await openDeleteDialog(page);
        await expectAccessible(page);
    });
}

test('settings fits on a 320px screen with 44px button targets', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    await onboard(page);
    await page.goto('/settings');
    await expect(page.getByRole('heading', { name: 'Settings', exact: true })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    const boxes = await Promise.all(
        ['Change username', 'Change password', 'Add a passkey', 'Sign out everywhere', 'Delete account'].map(name =>
            page.getByRole('button', { name }).boundingBox(),
        ),
    );
    for (const box of boxes) {
        expect(box?.height).toBeGreaterThanOrEqual(44);
    }
});
