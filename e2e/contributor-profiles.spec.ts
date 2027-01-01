import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import type { ParkResource } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { expectAccessible, expectShell, shown } from './expectations';
import { sheet } from './park-sheet';
import { addPark, setReviewFixture } from './seed';

async function signInContributor(page: Page) {
    const username = `Profile-${crypto.randomUUID().slice(0, 8)}`;
    const email = `${username.toLowerCase()}@example.test`;
    const password = 'a different test password';
    fixtureSql(
        `INSERT INTO users (public_id, name, email, email_verified_at, username, password, terms_version,
                            terms_accepted_at, joined_at, created_at, updated_at)
         VALUES (uuidv7(), '', :'email', now(), :'username', :'password_hash', '2026-12-01', now(), now(), now(), now());`,
        {
            email,
            username,
            password_hash: '$2y$12$abcdefghijklmnopqrstuuHckPXH/4xKEGzqViUZGE/fbtrl3x2pG',
        },
    );
    await page.goto('/sign-in');
    const signIn = sheet(page).getByRole('form', { name: 'Sign in' });
    await signIn.getByLabel('Email address').fill(email);
    await signIn.getByLabel('Password', { exact: true }).fill(password);
    await signIn.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL('/');
    setReviewFixture(username, 'contributor', true);
    return { username, email };
}

function fixtureSql(sql: string, variables: Record<string, string>) {
    execFileSync(
        'docker',
        [
            'compose',
            '-f',
            'compose.yml',
            'exec',
            '-T',
            'db',
            'psql',
            '-U',
            'padb_app',
            '-d',
            'padb',
            '-v',
            'ON_ERROR_STOP=1',
            ...Object.entries(variables).flatMap(([key, value]) => ['-v', `${key}=${value}`]),
        ],
        { input: sql },
    );
}

async function editCountry(page: Page, parkId: string) {
    await page.goto(`/parks/${parkId}`);
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill('France');
    await page.getByRole('option', { name: 'France' }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

function revisions(page: Page) {
    return sheet(page).getByRole('list', { name: 'Revisions' });
}

test('a profile shows when they joined and links their Revisions to each record, newest first', async ({
    page,
    browser,
}) => {
    const { username } = await signInContributor(page);
    const [first, second] = await Promise.all([
        addPark({ name: 'First Park', country: 'GB-ENG' }),
        addPark({ name: 'Second Park', country: 'GB-ENG' }),
    ]);
    await editCountry(page, first.id);
    await editCountry(page, second.id);
    const guestContext = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    const guest = await guestContext.newPage();
    const response = await guest.goto(`/contributors/${username}`);
    expect(response?.status()).toBe(200);
    await expect(guest).toHaveTitle(`${username} · Parks & Attractions Database`);
    await expect(sheet(guest).getByRole('heading', { level: 1, name: username })).toBeVisible();
    await expect(sheet(guest)).toContainText(/Joined \d{1,2} [A-Z][a-z]+ \d{4}/);
    await expect(sheet(guest)).not.toContainText('Contributor.');
    await expect(revisions(guest).getByRole('link')).toHaveText([second.name, first.name]);
    await expect(revisions(guest).getByRole('listitem')).toHaveText([/Saved .*accepted/i, /Saved .*accepted/i]);
    await expectShell(guest);
    await expectAccessible(guest);
    await revisions(guest).getByRole('link', { name: second.name }).click();
    await expect(guest).toHaveURL(parkUrl(second));
    await guestContext.close();
});

test('Load more appends older Revisions, announces them and moves focus on the last page', async ({
    browserErrors,
    page,
}) => {
    const { username } = await signInContributor(page);
    const park = await addPark({ name: 'A Park with history', country: 'GB-ENG' });
    await editCountry(page, park.id);
    fixtureSql(
        `INSERT INTO revisions (id, record_type, record_id, contributor_id, changes, schema_version, created_at, accepted_at)
         SELECT uuidv7(), record_type, record_id, contributor_id, changes, schema_version, now(), now()
         FROM revisions JOIN users ON users.id = revisions.contributor_id
         CROSS JOIN generate_series(1, 50) WHERE users.username = :'username';`,
        { username },
    );
    await page.goto(`/contributors/${username}`);
    const items = revisions(page).getByRole('listitem');
    await expect(items).toHaveCount(50);
    // The first request is deliberately answered with 503 to exercise the retry.
    await browserErrors.failRoute(page, url => url.pathname === `/contributors/${username}/revisions`, 503, {
        times: 1,
    });
    await sheet(page).getByRole('button', { name: 'Load more' }).click();
    await expect(sheet(page).getByRole('status')).toHaveText('The Revisions could not be loaded.');
    await sheet(page).getByRole('button', { name: 'Try again' }).click();
    await expect(items).toHaveCount(51);
    await expect(sheet(page).getByRole('status')).toHaveText('1 more Revision loaded.');
    await expect(sheet(page).getByRole('button', { name: 'Load more' })).toHaveCount(0);
    await expect(items.last()).toBeFocused();
    await items.last().getByRole('link').click();
    await expect(page).toHaveURL(parkUrl(park));
});

test('a profile names a higher role and says when there are no Revisions', async ({ page }) => {
    const { username } = await signInContributor(page);
    fixtureSql("UPDATE users SET role = 'moderator' WHERE username = :'username';", { username });
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page)).toContainText(/Moderator\. Joined /);
    await expect(sheet(page)).toContainText('No Revisions yet.');
});

test('an unknown username shows the not found page', async ({ page }) => {
    const response = await page.goto('/contributors/unknown-profile');
    expect(response?.status()).toBe(404);
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'Not found' })).toBeVisible();
});

test('authors in a Park’s history link to their profiles', async ({ page }) => {
    const { username } = await signInContributor(page);
    const binary = fileURLToPath(new URL('../target/debug/padb', import.meta.url));
    const dbPort = process.env.DB_PORT ?? '55432';
    const park: ParkResource = JSON.parse(
        execFileSync(binary, ['create-park'], {
            encoding: 'utf8',
            env: {
                ...process.env,
                APP_ENV: 'testing',
                DATABASE_URL: process.env.DATABASE_URL ?? `postgres://padb_app:padb@127.0.0.1:${dbPort}/padb`,
            },
            input: JSON.stringify({
                country: 'GB-ENG',
                name_history: [{ name: 'Park with authors', first_used: null }],
            }),
        }),
    );
    await editCountry(page, park.id);
    await revisions(page).getByRole('link', { name: username }).click();
    await expect(page).toHaveURL(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
    await page.goto(parkUrl(park));
    await revisions(page).getByRole('link', { name: 'system' }).click();
    await expect(page).toHaveURL('/contributors/system');
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'system' })).toBeVisible();
});

test('Your Revisions links to your own profile', async ({ page }) => {
    const { username } = await signInContributor(page);
    await page.goto('/settings');
    await sheet(page).getByRole('link', { name: 'your profile' }).click();
    await expect(page).toHaveURL(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
});

test('the account menu links to your own profile and passes axe', async ({ page }) => {
    const { username, email } = await signInContributor(page);
    await page.getByRole('button', { name: `Signed in as ${email}` }).click();
    const link = page.getByRole('menuitem', { name: 'Your profile' });
    await expect(link).toBeInViewport({ ratio: 1 });
    await shown(page.getByRole('menu'));
    await expectAccessible(page);
    await link.click();
    await expect(page.getByRole('menu')).toBeHidden();
    await expect(page).toHaveURL(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`a profile with a role and Revisions passes axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        const { username } = await signInContributor(page);
        const park = await addPark({ name: 'An accessible Park', country: 'GB-ENG' });
        await editCountry(page, park.id);
        fixtureSql("UPDATE users SET role = 'trusted_contributor' WHERE username = :'username';", { username });
        await page.goto(`/contributors/${username}`);
        await expect(sheet(page)).toContainText('Trusted Contributor.');
        await expect(revisions(page).getByRole('listitem')).toHaveCount(1);
        await expectAccessible(page);
    });
}
