import { randomUUID } from 'node:crypto';
import { type APIRequestContext, expect, type Page, test } from '@playwright/test';
import { expectAccessible } from './expectations';

const mailpit = `http://127.0.0.1:${process.env.MAILPIT_PORT ?? '8025'}`;
const password = 'a long test password';

async function emailLink(request: APIRequestContext, email: string, subject: string) {
    let link: string | undefined;
    await expect
        .poll(async () => {
            const search = await request.get(`${mailpit}/api/v1/search`, { params: { query: `to:${email}` } });
            const { messages } = (await search.json()) as { messages: Array<{ ID: string; Subject: string }> };
            const message = messages.find(message => message.Subject === subject);
            if (message) {
                const response = await request.get(`${mailpit}/api/v1/message/${message.ID}`);
                const { Text } = (await response.json()) as { Text: string };
                link = Text.split(/\r?\n/).find(line => line.startsWith('http'));
            }
            return link;
        })
        .toBeTruthy();
    if (!link) throw new Error('Expected an account link');
    return link;
}

async function register(page: Page, email: string) {
    await page.goto('/sign-up');
    await page.getByLabel('Email address').fill(email);
    await page.getByRole('button', { name: 'Sign up' }).click();
    await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
    return emailLink(page.request, email, 'Verify your email for PADB');
}

async function verifyEmail(page: Page, link: string) {
    await page.goto(link);
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
}

test('a verification link asks before replacing another account session', async ({ page }) => {
    const target = `switch-to-${randomUUID()}@example.test`;
    const current = `current-${randomUUID()}@example.test`;
    const targetLink = await register(page, target);
    await verifyEmail(page, await register(page, current));
    await expect(page.getByRole('button', { name: `Signed in as ${current}` })).toBeVisible();
    await page.goto(targetLink);
    await expect(page.getByRole('heading', { name: 'Switch accounts?' })).toBeVisible();
    await expect(page.getByText(`You are signed in as ${current}. This link is for ${target}.`)).toBeVisible();
    await expectAccessible(page);
    await page.getByRole('link', { name: 'Cancel' }).click();
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
    await expect(page.getByRole('button', { name: `Signed in as ${current}` })).toBeVisible();
    await page.goto(targetLink);
    await page.getByRole('button', { name: 'Continue' }).click();
    await expect(page.getByRole('button', { name: `Signed in as ${target}` })).toBeVisible();
});

test('verification signs in, and Onboarding returns to the page and updates the account menu', async ({ page }) => {
    const email = `${'reader'.repeat(10)}@${randomUUID()}.example`;
    const link = await register(page, email);
    await verifyEmail(page, link);
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
    const account = page.getByRole('button', { name: `Signed in as ${email}` });
    await account.click();
    await expect(page.getByRole('menuitem', { name: 'Sign out' })).toBeVisible();
    await expect(page.getByRole('menuitem', { name: 'Your profile' })).toHaveCount(0);
    await expect(page.getByRole('menuitem', { name: 'Settings' })).toHaveCount(0);
    await expectAccessible(page);

    await page.goto('/parks?country=GB');
    await expect(page).toHaveURL(/\/welcome\?/);
    const username = `Reader-${randomUUID().slice(0, 8)}`;
    await page.getByLabel('Username').fill(username);
    await page.getByLabel('New password').fill(password);
    await page.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await page.getByRole('button', { name: 'Finish onboarding' }).click();
    await expect(page).toHaveURL('/parks?country=GB');
    await account.click();
    await expect(page.getByRole('menu').getByText(username)).toBeVisible();
    await expect(page.getByRole('menuitem', { name: 'Your profile' })).toHaveAttribute(
        'href',
        `/contributors/${username}`,
    );
    await expect(page.getByRole('menuitem', { name: 'Settings' })).toHaveAttribute('href', '/settings');
    await expectAccessible(page);
    await page.getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(page.getByRole('link', { name: 'Sign in' })).toBeVisible();

    await page.goto('/sign-in');
    await page.getByLabel('Email address').fill(email);
    await page.getByLabel('Password', { exact: true }).fill(password);
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
    await expect(page).toHaveURL('/');
    await expect(account).toBeVisible();

    await account.click();
    await page.getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(page.getByRole('link', { name: 'Sign in' })).toBeVisible();
    await page.goto('/sign-in-link?redirect=%2Fparks');
    await page.getByLabel('Email address').fill(email);
    await page.getByRole('button', { name: 'Send sign-in link' }).click();
    await page.goto(await emailLink(page.request, email, 'Sign in to PADB'));
    await expect(page).toHaveURL('/parks');
    await expect(account).toBeVisible();
});

test('Welcome waits for all required fields and keeps them after validation errors', async ({ page }) => {
    await verifyEmail(page, await register(page, `welcome-validation-${randomUUID()}@example.test`));
    const username = page.getByLabel('Username');
    const newPassword = page.getByLabel('New password');
    const terms = page.getByRole('checkbox', { name: 'I accept the contributor terms' });
    const finish = page.getByRole('button', { name: 'Finish onboarding' });

    await expect(finish).toBeDisabled();
    await username.fill('Re');
    await expect(finish).toBeDisabled();
    await newPassword.fill('short');
    await expect(finish).toBeDisabled();
    await terms.check();
    await expect(finish).toBeEnabled();
    await finish.click();
    await expect(newPassword).toHaveAccessibleDescription(/at least 8 characters/);
    await expect(username).toHaveValue('Re');
    await expect(newPassword).toHaveValue('short');
    await expect(terms).toBeChecked();

    await newPassword.fill(password);
    await finish.click();
    await expect(username).toHaveAccessibleDescription('Use 3 to 30 characters.');
    await expect(username).toHaveValue('Re');
    await expect(newPassword).toHaveValue(password);
    await expect(terms).toBeChecked();
});

test('sign-up only asks for an email and associates errors with it', async ({ page }) => {
    await page.goto('/sign-up');
    const form = page.getByRole('form', { name: 'Sign up' });
    const email = form.getByLabel('Email address');
    await expect(form.getByLabel('Password', { exact: true })).toHaveCount(0);
    await email.fill('not an email');
    await form.getByRole('button', { name: 'Sign up' }).click();
    await expect(email).toHaveAccessibleDescription(/valid email address/);
});

test('the password reset page passes axe and a used link offers a replacement', async ({ page }) => {
    const email = `reset-${randomUUID()}@example.test`;
    const verification = await register(page, email);
    await verifyEmail(page, verification);
    await page.getByRole('button', { name: `Signed in as ${email}` }).click();
    await page.getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(page).toHaveURL('/');
    await page.goto('/forgot-password');
    await page.getByLabel('Email address').fill(email);
    await page.getByRole('button', { name: 'Send reset link' }).click();
    const link = await emailLink(page.request, email, 'Reset your PADB password');
    await page.emulateMedia({ colorScheme: 'light' });
    await page.goto(link);
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.reload();
    await expectAccessible(page);
    await page.getByLabel('New password').fill('a different long password');
    await page.getByRole('button', { name: 'Reset password' }).click();
    await expect(page).toHaveURL('/sign-in');
    await page.goto(link);
    await expect(page.getByRole('alert')).toContainText('Ask for a new one');
    await expect(page.getByRole('button', { name: 'Send reset link' })).toBeVisible();
});

test.describe('without JavaScript', () => {
    test.use({ javaScriptEnabled: false });

    test('the account form renders without a submit button before hydration', async ({ page }) => {
        await page.goto('/sign-up');
        await expect(page.getByLabel('Email address')).toBeVisible();
        await expect(page.getByRole('button', { name: 'Sign up' })).toHaveCount(0);
    });
});

for (const colorScheme of ['light', 'dark'] as const) {
    for (const path of ['/sign-up', '/sign-in', '/sign-in-link', '/forgot-password', '/check-your-email', '/terms']) {
        test(`${path} passes axe in ${colorScheme}`, async ({ page }) => {
            await page.emulateMedia({ colorScheme });
            await page.goto(path);
            await expectAccessible(page);
        });
    }
}

test('the welcome page fits a 320px screen', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    const email = `${'reader'.repeat(10)}@${randomUUID()}.example`;
    await verifyEmail(page, await register(page, email));
    await expect(page.getByRole('heading', { name: 'Welcome to PADB' })).toBeVisible();
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await page.getByRole('button', { name: `Signed in as ${email}` }).click();
    const menu = page.getByRole('menu');
    await expect(menu).toBeInViewport({ ratio: 1 });
    await expect(menu.getByRole('menuitem', { name: 'Sign out' })).toBeInViewport({ ratio: 1 });
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});
