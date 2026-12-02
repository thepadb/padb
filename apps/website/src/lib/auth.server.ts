// Accounts: Better Auth in the website, its tables in the auth schema, reached as the website's own Postgres role.
// Server only. See ADR 0013
import { passkey } from '@better-auth/passkey';
import { betterAuth } from 'better-auth';
import { APIError } from 'better-auth/api';
import { getMigrations } from 'better-auth/db/migration';
import { jwt, magicLink } from 'better-auth/plugins';
import { tanstackStartCookies } from 'better-auth/tanstack-start';
import { createTransport } from 'nodemailer';
import { Pool } from 'pg';
import { resetLinkLifetime, signInLinkLifetime } from '@/lib/account-messages';
import { emailLimit } from '@/lib/email-limit';

const production = process.env.NODE_ENV === 'production';

/** An environment variable, or `fallback` outside production; production refuses to start without it. */
function setting(name: string, fallback: string): string {
    const value = process.env[name];
    if (value) return value;
    if (production) throw new Error(`${name} is not set`);
    return fallback;
}

/** Whether new people may sign up; off unless `SIGNUPS_OPEN` is `true`, until review of Revisions exists (#29). */
export const signupsOpen = process.env.SIGNUPS_OPEN === 'true';

// No provider is named here: SMTP is whatever the environment points at, Mailpit locally
const mail = createTransport({
    host: setting('SMTP_HOST', 'localhost'),
    port: Number(setting('SMTP_PORT', '1025')),
    secure: process.env.SMTP_SECURE === 'true',
    auth: process.env.SMTP_USER ? { user: process.env.SMTP_USER, pass: process.env.SMTP_PASSWORD } : undefined,
});
const from = setting('EMAIL_FROM', 'PADB <noreply@localhost>');

async function sendEmail(to: string, subject: string, text: string) {
    await mail.sendMail({ from, to, subject, text });
}

/**
 * Sends without making the request wait, for emails only an account gets: awaited, a known address would be answered
 * more slowly than an unknown one, telling anyone which emails have accounts.
 */
function sendEmailInBackground(to: string, subject: string, text: string) {
    sendEmail(to, subject, text).catch(error => console.error(`Could not email ${subject}:`, error));
}

// However many places ask; past these, the page answers as usual and nothing is sent
const hour = 60 * 60 * 1000;
const signInLinksAllowed = emailLimit({ max: 5, windowMs: hour });
const resetsAllowed = emailLimit({ max: 3, windowMs: hour });

const baseURL = setting('BETTER_AUTH_URL', 'http://localhost:3100');

/**
 * The host passkeys belong to: each environment's own (`localhost`, `staging.thepadb.org`, `thepadb.org`), so a
 * passkey made for one is never offered by another. Outside production, the website's own host.
 */
const passkeyRelyingPartyId = setting('PASSKEY_RP_ID', new URL(baseURL).hostname);
{
    // Browsers refuse every passkey ceremony on a host outside the relying party's domain, so say so at start instead
    const host = new URL(baseURL).hostname;
    if (host !== passkeyRelyingPartyId && !host.endsWith(`.${passkeyRelyingPartyId}`)) {
        throw new Error(`PASSKEY_RP_ID ${passkeyRelyingPartyId} does not cover BETTER_AUTH_URL's host ${host}`);
    }
}

/** Who the internal API takes tokens for; it refuses tokens meant for anyone else. See ADR 0013 */
export const internalApiAudience = 'padb-internal-api';

export const auth = betterAuth({
    appName: 'Parks & Attractions Database',
    baseURL,
    secret: setting('BETTER_AUTH_SECRET', 'local-only-secret-not-for-any-deployed-site'),
    // Only the auth schema, which is all the website's role may use
    database: new Pool({
        connectionString: setting('AUTH_DATABASE_URL', 'postgres://padb_website:padb@localhost:55432/padb'),
        options: '-c search_path=auth',
    }),
    emailAndPassword: {
        enabled: true,
        // Unverified accounts can't edit, so they can't sign in either
        requireEmailVerification: true,
        sendResetPassword: async ({ user, url }) => {
            if (!resetsAllowed(user.email)) return;
            sendEmailInBackground(
                user.email,
                'Reset your PADB password',
                `Open this link to choose a new password for PADB:\n\n${url}\n\nIt works once, within ${resetLinkLifetime.words}. If you didn't ask to reset your password, ignore this email.`,
            );
        },
        resetPasswordTokenExpiresIn: resetLinkLifetime.seconds,
        // Whoever knew the old password is signed out everywhere
        revokeSessionsOnPasswordReset: true,
    },
    emailVerification: {
        sendOnSignUp: true,
        sendOnSignIn: true,
        autoSignInAfterVerification: true,
        sendVerificationEmail: async ({ user, url }) => {
            await sendEmail(
                user.email,
                'Verify your email for PADB',
                `Open this link to verify your email address and sign in to PADB:\n\n${url}\n\nIf you didn't sign up, ignore this email.`,
            );
        },
    },
    // Only each emailed link's token's hash is kept, so a leaked table can't sign anyone in or reset a password
    verification: { storeIdentifier: 'hashed' },
    // Tokens are made only on the server, so the browser is never handed one. See ADR 0013
    disabledPaths: ['/token'],
    // In memory: there is one website container (#29)
    rateLimit: { enabled: true, storage: 'memory' },
    databaseHooks: {
        user: {
            create: {
                before: async () => {
                    if (!signupsOpen) {
                        throw new APIError('FORBIDDEN', { code: 'SIGNUPS_CLOSED', message: 'Sign-ups are closed.' });
                    }
                },
            },
        },
    },
    plugins: [
        // Short-lived tokens for the internal API, made only by server functions, and its keys published at /api/auth/jwks.
        // See ADR 0013
        jwt({
            jwt: {
                issuer: baseURL,
                audience: internalApiAudience,
                // Only the user ID, as `sub`: the API needs nothing else, and the email stays out of every token
                definePayload: () => ({}),
            },
            // Never handed to the browser
            disableSettingJwtHeader: true,
        }),
        // Signs in an existing account only: making accounts is sign-up's, which may be closed
        magicLink({
            disableSignUp: true,
            expiresIn: signInLinkLifetime.seconds,
            sendMagicLink: async ({ email, url }, ctx) => {
                // Nothing sent to an address with no account; the page says the same either way, so it never tells
                // anyone which emails have accounts
                if (!(await ctx?.context.internalAdapter.findUserByEmail(email))) return;
                if (!signInLinksAllowed(email)) return;
                sendEmailInBackground(
                    email,
                    'Sign in to PADB',
                    `Open this link to sign in to PADB:\n\n${url}\n\nIt works once, within ${signInLinkLifetime.words}. If you didn't ask to sign in, ignore this email.`,
                );
            },
        }),
        // Added in settings, by someone signed in, and used to sign in: nobody signs up with one, since adding one
        // needs a session (`registration.requireSession`, set though it is the default, so a change to it can't quietly
        // allow sign-up by passkey). Signing in with one never checks the email is verified: it needn't, since only a
        // verified account can have a session to add one with
        passkey({ rpID: passkeyRelyingPartyId, registration: { requireSession: true } }),
        tanstackStartCookies(),
    ],
});

/**
 * Better Auth's tables, brought up to date once per start; `server.ts` waits for it before serving. See ADR 0020
 *
 * Then the key tokens are signed with is made, if there is none yet, before anyone signs in: made on first use instead,
 * requests arriving together could each make one, and the API, having fetched the keys after the first, would refuse
 * the others' tokens until it fetched them again. See ADR 0013
 */
export const migrated = getMigrations(auth.options)
    .then(({ runMigrations }) => runMigrations())
    .then(() => auth.api.getJwks());
