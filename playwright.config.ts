import { randomBytes } from 'node:crypto';
import { defineConfig, devices } from '@playwright/test';

const baseURL = 'http://localhost:18000';
const ssrURL = 'http://127.0.0.1:13714';
const dbPort = process.env.DB_PORT ?? '55432';

export default defineConfig({
    testDir: './e2e',
    fullyParallel: true,
    workers: 2,
    forbidOnly: !!process.env.CI,
    use: { ...devices['Desktop Chrome'], baseURL, trace: 'retain-on-failure' },
    webServer: [
        {
            command: 'pnpm exec vp build && pnpm exec vp build --ssr && node bootstrap/ssr/app.js',
            url: `${ssrURL}/health`,
            timeout: 120_000,
        },
        {
            command: 'cargo build --locked && target/debug/padb migrate:isolated && exec target/debug/padb serve',
            url: `${baseURL}/health`,
            timeout: 300_000,
            env: {
                APP_ENV: 'e2e',
                APP_DEBUG: 'false',
                APP_KEY: `base64:${randomBytes(32).toString('base64')}`,
                APP_URL: baseURL,
                SERVER_HOST: '127.0.0.1',
                SERVER_PORT: new URL(baseURL).port,
                DATABASE_URL: process.env.DATABASE_URL ?? `postgres://padb_app:padb@127.0.0.1:${dbPort}/padb`,
                DB_READ_ONLY_URL: process.env.DB_READ_ONLY_URL ?? `postgres://padb_read:padb@127.0.0.1:${dbPort}/padb`,
                INERTIA_SSR: 'true',
                SIGNUPS_OPEN: 'true',
                MAIL_MAILER: 'smtp',
                MAIL_HOST: '127.0.0.1',
                MAIL_PORT: process.env.SMTP_PORT ?? '1025',
                QUEUE_CONNECTION: 'database',
                AWS_BUCKET: 'padb-e2e',
                AWS_URL: 'https://downloads.example.com',
            },
        },
    ],
});
