import type { Page } from '@playwright/test';
import { Client } from 'pg';
import { expectAccessible, expectShell } from './expectations';
import { emailsTo, linkEmailedTo, newEmail } from './mail';
import { authDatabaseUrl, closedWebsiteUrl } from './servers';
import { expect, test } from './test';

// Signing up with an email and password, verifying it, onboarding, signing in and out, by password or an emailed
// link, and resetting a forgotten password. See ADR 0013

const password = 'correct horse battery';

/** A client address no other test uses, as the deployed proxy sets it. */
function newClientAddress(): string {
    const octet = () => Math.floor(Math.random() * 254) + 1;
    return `10.${octet()}.${octet()}.${octet()}`;
}

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** Asks Better Auth's `path` `times` times at once, each from a client address of its own, so only per-email limits apply. */
async function askFromEverywhere(page: Page, path: string, data: object, times: number) {
    const responses = await Promise.all(
        Array.from({ length: times }, () =>
            page.request.post(path, { data, headers: { 'x-forwarded-for': newClientAddress() } }),
        ),
    );
    expect(responses.map(response => response.status())).toEqual(Array(times).fill(200));
}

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

/** Onboards as `email`, then signs out, ending signed out with an account to sign in to and one email sent. */
async function haveAccount(page: Page, email: string) {
    await onboard(page, email);
    await header(page).getByRole('button', { name: 'Sign out' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
}

/** Asks for a sign-in link for `email`, starting from the sign-in page at `from`. */
async function askForSignInLink(page: Page, email: string, from = '/sign-in') {
    await page.goto(from);
    await page.getByRole('link', { name: 'Email me a sign-in link' }).click();
    const form = page.getByRole('form', { name: 'Email me a link' });
    await form.getByLabel('Email').fill(email);
    await form.getByRole('button', { name: 'Email me a link' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Check your email' })).toBeVisible();
}

/** Asks for a password reset for `email`, starting from the sign-in page. */
async function askForPasswordReset(page: Page, email: string) {
    await page.goto('/sign-in');
    await page.getByRole('link', { name: 'Forgot your password?' }).click();
    const form = page.getByRole('form', { name: 'Reset my password' });
    await form.getByLabel('Email').fill(email);
    await form.getByRole('button', { name: 'Reset my password' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Check your email' })).toBeVisible();
}

/** Chooses `newPassword` on the page an emailed reset link opens. */
async function chooseNewPassword(page: Page, newPassword: string) {
    const form = page.getByRole('form', { name: 'Choose a new password' });
    await form.getByLabel('New password').fill(newPassword);
    await form.getByRole('button', { name: 'Choose a new password' }).click();
    await expect(page.getByRole('main')).toContainText('Your password has changed.');
}

/** Whether Better Auth has a user for `email`, read from its own table as the website's role. See ADR 0020 */
async function userExists(email: string): Promise<boolean> {
    const client = new Client({ connectionString: authDatabaseUrl });
    await client.connect();
    try {
        const { rowCount } = await client.query('select 1 from auth."user" where email = $1', [email]);
        return rowCount === 1;
    } finally {
        await client.end();
    }
}

/** Sends the email-only form at `path` for `email` until it says to wait, as it should within a minute. */
async function expectRateLimited(page: Page, path: string, formName: string, email: string) {
    await expect(async () => {
        await page.goto(path);
        const form = page.getByRole('form', { name: formName });
        await form.getByLabel('Email').fill(email);
        await form.getByRole('button', { name: formName }).click();
        await expect(page.getByRole('alert')).toHaveText('Too many tries. Wait a minute, then try again.', {
            timeout: 1000,
        });
    }).toPass({ timeout: 20_000 });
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

test.describe('signing in with an emailed link', () => {
    test('the link signs you in, returning you where you started', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askForSignInLink(page, email, '/sign-in?redirect=%2Fparks');
        await expect(page.getByRole('main')).toContainText(email);
        await page.goto(await linkEmailedTo(email, 2));
        await expect(page).toHaveURL('/parks');
        await expect(header(page)).toContainText(`Signed in as ${email}`);
    });

    test('a link works once', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askForSignInLink(page, email);
        const link = await linkEmailedTo(email, 2);
        await page.goto(link);
        await header(page).getByRole('button', { name: 'Sign out' }).click();
        await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
        await page.goto(link);
        await expect(page.getByRole('alert')).toHaveText('That link has expired or been used. Ask for a new one.');
        await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
    });

    test('an address with no account gets no email, and no account is made', async ({ page }) => {
        const email = newEmail();
        // Answered as for anyone, so it never tells anyone which emails have accounts
        await askForSignInLink(page, email);
        await expect(page.getByRole('main')).toContainText(email);
        expect(await emailsTo(email)).toBe(0);
        expect(await userExists(email)).toBe(false);
    });

    test('asking for links is rate limited', async ({ page }) => {
        await expectRateLimited(page, '/sign-in-link', 'Email me a link', newEmail());
    });

    test('an address is sent at most 5 links an hour, however many places ask', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askFromEverywhere(page, '/api/auth/sign-in/magic-link', { email, callbackURL: '/' }, 6);
        // The verification email, then 5 links
        await expect.poll(() => emailsTo(email)).toBe(6);
    });
});

test.describe('resetting a forgotten password', () => {
    test('the emailed link lets you choose a new password; the old one stops working', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askForPasswordReset(page, email);
        await expect(page.getByRole('main')).toContainText(email);
        await page.goto(await linkEmailedTo(email, 2));
        await chooseNewPassword(page, 'a brand new password');

        await signIn(page, email);
        await expect(page.getByRole('alert')).toHaveText("That email and password don't match.");
        await signIn(page, email, 'a brand new password');
        await expect(page).toHaveURL('/');
        await expect(header(page)).toContainText(`Signed in as ${email}`);
    });

    test('a reset link works once', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askForPasswordReset(page, email);
        const link = await linkEmailedTo(email, 2);
        await page.goto(link);
        await chooseNewPassword(page, 'a brand new password');
        await page.goto(link);
        await expect(page.getByRole('alert')).toHaveText('That link has expired or been used. Ask for a new one.');
        await expect(page.getByRole('form', { name: 'Choose a new password' })).toHaveCount(0);
    });

    test('an address with no account gets no email', async ({ page }) => {
        const email = newEmail();
        await askForPasswordReset(page, email);
        expect(await emailsTo(email)).toBe(0);
    });

    test('asking for resets is rate limited', async ({ page }) => {
        await expectRateLimited(page, '/forgot-password', 'Reset my password', newEmail());
    });

    test('an address is sent at most 3 resets an hour, however many places ask', async ({ page }) => {
        const email = newEmail();
        await haveAccount(page, email);
        await askFromEverywhere(page, '/api/auth/request-password-reset', { email, redirectTo: '/reset-password' }, 4);
        // The verification email, then 3 resets
        await expect.poll(() => emailsTo(email)).toBe(4);
    });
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

        for (const path of [
            '/sign-up',
            '/sign-in',
            '/sign-in-link',
            '/sign-in-link?error=INVALID_TOKEN',
            '/forgot-password',
            '/reset-password?token=not-a-real-token',
            '/reset-password?error=INVALID_TOKEN',
            '/check-your-email?email=someone@example.com',
            '/check-your-email?email=someone@example.com&for=sign-in',
            '/check-your-email?email=someone@example.com&for=reset',
            '/terms',
        ]) {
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
