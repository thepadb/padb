import { defineConfig, devices } from '@playwright/test';
import { apiUrl, authDatabaseUrl, closedWebsiteUrl, databaseUrl, internalApiUrl, websiteUrl } from './e2e/servers';

const port = (url: string) => new URL(url).port;

// Run through `just test-e2e`, which starts Postgres and empties the tests' database first.
export default defineConfig({
    testDir: 'e2e',
    fullyParallel: true,
    forbidOnly: !!process.env.CI,
    reporter: 'list',
    use: { baseURL: websiteUrl, trace: 'retain-on-failure' },
    projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
    webServer: [
        {
            command: 'cargo run -p padb-api',
            cwd: '../..',
            url: `${apiUrl}/health`,
            env: {
                DATABASE_URL: databaseUrl,
                PUBLIC_ADDR: `127.0.0.1:${port(apiUrl)}`,
                INTERNAL_ADDR: `127.0.0.1:${port(internalApiUrl)}`,
            },
            // The first run compiles the API
            timeout: 600_000,
            reuseExistingServer: false,
        },
        ...[
            { url: websiteUrl, signupsOpen: 'true' },
            { url: closedWebsiteUrl, signupsOpen: 'false' },
        ].map(({ url, signupsOpen }) => ({
            command: `pnpm exec vite dev --host 127.0.0.1 --port ${port(url)} --strictPort`,
            url,
            env: {
                API_URL: apiUrl,
                AUTH_DATABASE_URL: authDatabaseUrl,
                BETTER_AUTH_URL: url,
                SIGNUPS_OPEN: signupsOpen,
                SMTP_HOST: '127.0.0.1',
                SMTP_PORT: process.env.SMTP_PORT ?? '1025',
            },
            reuseExistingServer: false,
        })),
    ],
});
