import { execFileSync } from 'node:child_process';
import { expect, type Page, test } from '@playwright/test';
import { parkParam } from '@/lib/park';
import { verifiedPassword } from './account';
import { expectAccessible, expectShell } from './expectations';
import { sheet } from './park-sheet';
import { addPark } from './seed';

const username = () => `Terms-${crypto.randomUUID().slice(0, 8)}`;
const dialog = (page: Page) => page.getByRole('dialog', { name: 'The contributor terms have changed' });
const pencil = (page: Page) => sheet(page).getByRole('button', { name: 'Edit country' });
const heading = (page: Page) =>
    sheet(page).getByRole('heading', { level: 1, name: 'The contributor terms have changed' });
const accept = (page: Page) => page.getByRole('button', { name: 'Accept and continue' }).click();

async function openBeforeAssetUpdate(page: Page, path: string) {
    await page.route(
        path,
        async route => {
            const response = await route.fetch();
            const html = await response.text();
            await route.fulfill({
                response,
                body: html.replace(
                    /(<script data-page="app" type="application\/json">)(.*?)<\/script>/s,
                    (_, opening, json) =>
                        `${opening}${JSON.stringify({ ...JSON.parse(json), version: 'before-the-terms-release' })}</script>`,
                ),
            });
        },
        { times: 1 },
    );
    await page.goto(path);
}

function assetReload(page: Page) {
    return page.waitForResponse(response => {
        const headers = response.headers();
        return response.status() === 409 && !!headers['x-inertia-location'] && !!headers['x-inertia-version'];
    });
}

function runSql(sql: string, variables: Record<string, string>) {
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

function putOnOldTerms(name: string) {
    runSql("UPDATE users SET terms_version = '2000-01-01' WHERE username = :'username';", {
        username: name,
    });
}

async function onboard(page: Page, old = false) {
    const name = username();
    const email = `${name.toLowerCase()}@example.test`;
    runSql(
        `INSERT INTO users (public_id, name, email, email_verified_at, password, created_at, updated_at)
         VALUES (:'public_id', '', :'email', now(), :'password_hash', now(), now());`,
        {
            public_id: crypto.randomUUID(),
            email,
            // bcrypt hash of verifiedPassword.
            password_hash: '$2b$12$abcdefghijklmnopqrstuuHckPXH/4xKEGzqViUZGE/fbtrl3x2pG',
        },
    );
    await page.goto('/sign-in?redirect=%2Fwelcome');
    const signIn = sheet(page).getByRole('form', { name: 'Sign in' });
    await signIn.getByLabel('Email address').fill(email);
    await signIn.getByLabel('Password', { exact: true }).fill(verifiedPassword);
    await signIn.getByRole('button', { name: 'Sign in' }).click();
    await page.getByLabel('Username').fill(name);
    await page.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await page.getByRole('button', { name: 'Finish onboarding' }).click();
    await expect(page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'New Park' })).toBeVisible();
    runSql("UPDATE users SET review_passed_at = now() WHERE username = :'username';", { username: name });
    if (old) putOnOldTerms(name);
    return name;
}

test('opening /parks/new on old terms asks for the new ones, then returns to it', async ({ page }) => {
    await onboard(page, true);
    await page.goto('/parks/new');
    await expect(page).toHaveURL('/accept-terms?redirect=%2Fparks%2Fnew');
    await expect(heading(page)).toBeVisible();
    await expect(sheet(page)).toContainText('Your username is public.');
    await expectShell(page);
    await accept(page);
    await expect(page).toHaveURL('/parks/new');
    await page.reload();
    await expect(sheet(page).getByRole('form', { name: 'New Park' })).toBeVisible();
});

test('a pencil on old terms asks in place, then opens its editor', async ({ page }) => {
    const park = await addPark({ name: 'Terms Park', country: 'GB' });
    await onboard(page, true);
    const path = `/parks/${parkParam(park)}`;
    await page.goto(path);
    await pencil(page).click();
    await expect(dialog(page)).toContainText('Your username is public.');
    await expectAccessible(page);
    await accept(page);
    await expect(dialog(page)).toBeHidden();
    await expect(page).toHaveURL(path);
    await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeVisible();
});

test('an acceptance already submitted cannot be dismissed before it resumes the edit', async ({ page }) => {
    const park = await addPark({ name: 'Pending Terms Park', country: 'GB' });
    await onboard(page, true);
    await page.goto(`/parks/${parkParam(park)}`);
    await pencil(page).click();
    const { promise, resolve } = Promise.withResolvers<void>();
    await page.route('**/accept-terms', async route => {
        await promise;
        await route.continue();
    });
    try {
        await accept(page);
        const cancel = dialog(page).getByRole('button', { name: 'Cancel' });
        await expect(cancel).toBeDisabled();
        await page.keyboard.press('Escape');
        await expect(dialog(page)).toBeVisible();
    } finally {
        resolve();
    }
    await expect(dialog(page)).toBeHidden();
    await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeVisible();
});

test('cancelling leaves the sheet unchanged and asks again next time', async ({ page }) => {
    const park = await addPark({ name: 'Cancelled Terms Park', country: 'GB' });
    await onboard(page, true);
    await page.goto(`/parks/${parkParam(park)}`);
    await pencil(page).click();
    await dialog(page).getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog(page)).toBeHidden();
    await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeHidden();
    await expect(pencil(page)).toBeFocused();
    await pencil(page).click();
    await expect(dialog(page)).toBeVisible();
});

test('a save refused after terms changed resumes with the original draft', async ({ page }) => {
    const park = await addPark({ name: 'Changed Terms Park', country: 'GB' });
    const name = await onboard(page);
    await page.goto(`/parks/${parkParam(park)}`);
    await pencil(page).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await expect(form).toBeVisible();
    putOnOldTerms(name);
    await form.getByRole('combobox', { name: 'New country' }).fill('irel');
    await page.getByRole('option', { name: 'Ireland' }).click();
    const save = form.getByRole('button', { name: 'Save' });
    await save.click();
    await dialog(page).getByRole('button', { name: 'Cancel' }).click();
    await expect(form).toBeVisible();
    await expect(form.getByText('Currently United Kingdom')).toBeVisible();
    await expect(form.getByRole('combobox', { name: 'New country' })).toHaveValue('Ireland');
    await save.click();
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
    await page.reload();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
});

test('a New Park draft also survives terms changing before save', async ({ page }) => {
    const name = await onboard(page);
    await page.goto('/parks/new');
    const form = sheet(page).getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name').fill('New Terms Park');
    await form.getByRole('combobox', { name: 'Country' }).fill('Ireland');
    await page.getByRole('option', { name: 'Ireland' }).click();
    putOnOldTerms(name);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(sheet(page).getByRole('heading', { name: 'New Terms Park' })).toBeVisible();
});

test('a Park draft survives a terms release that reloads the page', async ({ page }) => {
    const park = await addPark({ name: 'Park Before Terms Release', country: 'GB' });
    const name = await onboard(page);
    await openBeforeAssetUpdate(page, `/parks/${parkParam(park)}`);
    await pencil(page).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    const country = form.getByRole('combobox', { name: 'New country' });
    await country.fill('Ireland');
    await page.getByRole('option', { name: 'Ireland' }).click();
    putOnOldTerms(name);

    const reloaded = assetReload(page);
    await form.getByRole('button', { name: 'Save' }).click();
    await reloaded;
    await expect(dialog(page)).toBeVisible();
    await dialog(page).getByRole('button', { name: 'Cancel' }).click();
    await expect(country).toHaveValue('Ireland');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
});

test('a New Park draft survives a terms release that reloads the page', async ({ page }) => {
    const name = await onboard(page);
    await openBeforeAssetUpdate(page, '/parks/new');
    const form = sheet(page).getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name').fill('Park Draft Before Release');
    await form.getByRole('combobox', { name: 'Country' }).fill('Ireland');
    await page.getByRole('option', { name: 'Ireland' }).click();
    putOnOldTerms(name);

    const reloaded = assetReload(page);
    await form.getByRole('button', { name: 'Save' }).click();
    await reloaded;
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(sheet(page).getByRole('heading', { name: 'Park Draft Before Release' })).toBeVisible();
});

test('a list draft survives a terms release that reloads the page', async ({ page }) => {
    const park = await addPark({ name: 'Areas Before Terms Release', country: 'GB' });
    const name = await onboard(page);
    await openBeforeAssetUpdate(page, `/parks/${parkParam(park)}`);
    await sheet(page).getByRole('button', { name: 'Edit Areas' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Areas' });
    await form.getByRole('button', { name: 'Add an Area' }).click();
    await form.getByRole('textbox', { name: 'Name' }).fill('Recovered Area');
    putOnOldTerms(name);

    const reloaded = assetReload(page);
    await form.getByRole('button', { name: 'Save' }).click();
    await reloaded;
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(form).toBeHidden();
    await expect(sheet(page).getByText('Recovered Area')).toBeVisible();
});

test('a username draft survives a terms release that reloads the page', async ({ page }) => {
    const name = await onboard(page);
    await openBeforeAssetUpdate(page, '/settings');
    const form = sheet(page).getByRole('form', { name: 'Change username' });
    const next = username();
    await form.getByLabel('Username').fill(next);
    putOnOldTerms(name);

    const reloaded = assetReload(page);
    await form.getByRole('button', { name: 'Change username' }).click();
    await reloaded;
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(form.getByRole('status')).toHaveText('Your username has changed.');
    await page.reload();
    await expect(form.getByLabel('Username')).toHaveValue(next);
});

test('a username change on old terms asks for the new ones, then changes it', async ({ page }) => {
    await onboard(page, true);
    await page.goto('/settings');
    const form = sheet(page).getByRole('form', { name: 'Change username' });
    const next = username();
    await form.getByLabel('Username').fill(next);
    await form.getByRole('button', { name: 'Change username' }).click();
    await expect(dialog(page)).toBeVisible();
    await accept(page);
    await expect(form.getByRole('status')).toHaveText('Your username has changed.');
    await page.reload();
    await expect(form.getByLabel('Username')).toHaveValue(next);
});

test('a Contributor on current terms is not asked to accept them', async ({ page }) => {
    await onboard(page);
    await page.goto('/accept-terms?redirect=%2Fparks%2Fnew');
    await expect(page).toHaveURL('/parks/new');
    await expect(dialog(page)).toBeHidden();
});

test('the terms acceptance page passes axe', async ({ page }) => {
    await onboard(page, true);
    await page.goto('/accept-terms');
    await expect(heading(page)).toBeVisible();
    await expectAccessible(page);
});
