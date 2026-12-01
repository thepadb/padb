// Accounts: Better Auth in the website, its tables in the auth schema, reached as the website's own Postgres role.
// Server only. See ADR 0013
import { betterAuth } from 'better-auth';
import { APIError } from 'better-auth/api';
import { getMigrations } from 'better-auth/db/migration';
import { tanstackStartCookies } from 'better-auth/tanstack-start';
import { createTransport } from 'nodemailer';
import { Pool } from 'pg';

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

export const auth = betterAuth({
    appName: 'Parks & Attractions Database',
    baseURL: setting('BETTER_AUTH_URL', 'http://localhost:3100'),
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
    plugins: [tanstackStartCookies()],
});

/** Better Auth's tables, brought up to date once per start; `server.ts` waits for it before serving. See ADR 0020 */
export const migrated = getMigrations(auth.options).then(({ runMigrations }) => runMigrations());
