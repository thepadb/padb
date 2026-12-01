import type { Page } from '@playwright/test';
import { expectAccessible, expectShell } from './expectations';
import { emailsTo, linkEmailedTo, newEmail } from './mail';
import { closedWebsiteUrl } from './servers';
import { expect, test } from './test';

// Signing up with an email and password, verifying it, onboarding, signing in and out. See ADR 0013

const password = 'correct horse battery';

// Rate limits count per address, so each test comes from its own, as people behind the deployed proxy do
test.beforeEach(async ({ page }) => {
    const octet = () => Math.floor(Math.random() * 254) + 1;
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': `10.${octet()}.${octet()}.${octet()}` });
});

const header = (page: Page) => page.getByRole('banner');

async function signUp(page: Page, email: string) {
    await page.goto('/sign-up');
    const form = page.getByRole('form', { name: 'Sign up' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(password);
    await form.getByRole('button', { name: 'Sign up' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Check your email' })).toBeVisible();
}

async function signIn(page: Page, email: string, withPassword = password) {
    await page.goto('/sign-in');
    const form = page.getByRole('form', { name: 'Sign in' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill(withPassword);
    await form.getByRole('button', { name: 'Sign in' }).click();
}

/** A username no other test uses. */
function newUsername(): string {
    return `someone_${crypto.randomUUID().slice(0, 8)}`;
}

/** Fills in the welcome page and sends it. */
async function chooseUsername(page: Page, username: string, acceptTerms = true) {
    const form = page.getByRole('form', { name: 'Welcome' });
    const start = form.getByRole('button', { name: 'Start editing' });
    // Shown once hydrated, before which the checkbox can't be ticked
    await expect(start).toBeVisible();
    await form.getByLabel('Username').fill(username);
    if (acceptTerms) await form.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await start.click();
}

/** Signs up as `email`, follows the emailed link and onboards as `username`, ending on the home page. */
async function onboard(page: Page, email: string, username = newUsername()) {
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await chooseUsername(page, username);
    await expect(page).toHaveURL('/');
}

test('signing up sends a verification email, whose link signs you in', async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await expect(page.getByRole('main')).toContainText(email);
    await page.goto(await linkEmailedTo(email));
    await expect(header(page)).toContainText(`Signed in as ${email}`);
});

test("you can't sign in until you've verified your email", async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await signIn(page, email);
    await expect(page.getByRole('alert')).toHaveText("Verify your email first: we've sent you a new link.");
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
    await expect.poll(() => emailsTo(email)).toBe(2);
});

test('your first sign-in leads to the welcome page, where choosing a username finishes onboarding', async ({
    page,
}) => {
    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await expect(page).toHaveURL('/welcome?redirect=%2F');
    await expect(page.getByRole('heading', { level: 1, name: 'Welcome to PADB' })).toBeVisible();
    await expectShell(page);
    await chooseUsername(page, newUsername());
    await expect(page).toHaveURL('/');
    // Done once: the welcome page sends you on
    await page.goto('/welcome');
    await expect(page).toHaveURL('/');
});

test('until you onboard, every page leads to the welcome page, which returns you there', async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await page.goto('/parks?country=GB');
    await expect(page).toHaveURL('/welcome?redirect=%2Fparks%3Fcountry%3DGB');
    // The terms it asks you to accept can be read first
    await page.goto('/terms');
    await expect(page.getByRole('heading', { level: 1, name: 'Contributor terms' })).toBeVisible();
    await expectShell(page);
    await page.goto('/parks?country=GB');
    await chooseUsername(page, newUsername());
    await expect(page).toHaveURL('/parks?country=GB');
});

test('the welcome page says what is wrong beside each field', async ({ page }) => {
    const taken = newUsername();
    await onboard(page, newEmail(), taken);
    await header(page).getByRole('button', { name: 'Sign out' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();

    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    const form = page.getByRole('form', { name: 'Welcome' });
    const username = form.getByLabel('Username');
    const terms = form.getByRole('checkbox', { name: 'I accept the contributor terms' });

    await chooseUsername(page, 'has spaces', false);
    await expect(username).toHaveAccessibleDescription(/ Use only letters, numbers, _ and -\.$/);
    await expect(terms).toHaveAccessibleDescription(/ Accept the contributor terms to continue\.$/);

    // Taken is known only to the API, so this one comes back from it; in another case it is still taken
    await chooseUsername(page, taken.toUpperCase());
    await expect(username).toHaveAccessibleDescription(/ That username is taken\. Choose another\.$/);
    await expect(page).toHaveURL(/\/welcome/);
});

test('once onboarded, you can sign out and sign in again with your password, skipping the welcome page', async ({
    page,
}) => {
    const email = newEmail();
    await onboard(page, email);
    await header(page).getByRole('button', { name: 'Sign out' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
    await expect(header(page)).not.toContainText(email);

    await signIn(page, email);
    await expect(page).toHaveURL('/');
    await expect(header(page)).toContainText(`Signed in as ${email}`);
    // The session lasts across pages and reloads
    await page.goto('/parks');
    await expect(header(page)).toContainText(`Signed in as ${email}`);
});

test('a wrong password is refused without saying which part was wrong', async ({ page }) => {
    const email = newEmail();
    await onboard(page, email);
    await header(page).getByRole('button', { name: 'Sign out' }).click();
    await signIn(page, email, 'not the password');
    await expect(page.getByRole('alert')).toHaveText("That email and password don't match.");
});

test('repeated failed sign-ins are rate limited', async ({ page }) => {
    const email = newEmail();
    await page.goto('/sign-in');
    const form = page.getByRole('form', { name: 'Sign in' });
    await form.getByLabel('Email').fill(email);
    await form.getByLabel('Password').fill('not the password');
    const alert = page.getByRole('alert');
    await expect(async () => {
        await form.getByRole('button', { name: 'Sign in' }).click();
        await expect(alert).toHaveText('Too many tries. Wait a minute, then try again.', { timeout: 1000 });
    }).toPass({ timeout: 15_000 });
});

test('the form says what is wrong beside each field', async ({ page }) => {
    await page.goto('/sign-up');
    const form = page.getByRole('form', { name: 'Sign up' });
    await form.getByLabel('Email').fill('not an email');
    await form.getByLabel('Password').fill('short');
    await form.getByRole('button', { name: 'Sign up' }).click();
    await expect(form.getByLabel('Email')).toHaveAccessibleDescription(
        'Enter an email address, like name@example.com.',
    );
    await expect(form.getByLabel('Password')).toHaveAccessibleDescription(/Use at least 8 characters\./);
});

test.describe('with sign-ups closed', () => {
    test('the sign-up page says so, with no form', async ({ page }) => {
        await page.goto(`${closedWebsiteUrl}/sign-up`);
        await expect(page.getByRole('main')).toContainText('Sign-ups are closed for now');
        await expect(page.getByRole('form', { name: 'Sign up' })).toHaveCount(0);
        await expectAccessible(page);
    });

    test('signing up is refused: no account is made and no email sent', async ({ page }) => {
        const email = newEmail();
        // Answered like any sign-up, so it never tells anyone which emails have accounts
        await page.request.post(`${closedWebsiteUrl}/api/auth/sign-up/email`, {
            data: { email, password, name: '' },
            headers: { origin: closedWebsiteUrl },
        });
        await signIn(page, email);
        await expect(page.getByRole('alert')).toHaveText("That email and password don't match.");
        expect(await emailsTo(email)).toBe(0);
    });
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme });

        for (const path of ['/sign-up', '/sign-in', '/check-your-email?email=someone@example.com', '/terms']) {
            test(`${path} passes axe`, async ({ page }) => {
                await page.goto(path);
                await expectAccessible(page);
            });
        }

        test('the header and the welcome page pass axe when signed in', async ({ page }) => {
            const email = newEmail();
            await signUp(page, email);
            await page.goto(await linkEmailedTo(email));
            await expect(page.getByRole('heading', { level: 1, name: 'Welcome to PADB' })).toBeVisible();
            await expect(header(page)).toContainText(email);
            await expectAccessible(page);
        });
    });
}

test.describe('signed in on a phone', () => {
    test.use({ viewport: { width: 320, height: 640 }, hasTouch: true });

    test('the welcome page never scrolls sideways', async ({ page }) => {
        const email = newEmail();
        await signUp(page, email);
        await page.goto(await linkEmailedTo(email));
        await expect(page.getByRole('heading', { level: 1, name: 'Welcome to PADB' })).toBeVisible();
        const overflow = await page.evaluate(
            () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow).toBe(0);
    });

    test('a long email shortens to fit, keeping Sign out in reach', async ({ page }) => {
        const email = `someone-with-a-very-long-address-${newEmail()}`;
        await signUp(page, email);
        await page.goto(await linkEmailedTo(email));
        await expect(header(page)).toContainText(`Signed in as ${email}`);
        const overflow = await page.evaluate(
            () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow).toBe(0);
        await expect(header(page).getByRole('button', { name: 'Sign out' })).toBeInViewport({ ratio: 1 });
    });
});
