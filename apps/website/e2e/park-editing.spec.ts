import type { Park } from '@padb/api-client';
import type { Page } from '@playwright/test';
import { header, newClientAddress, onboard, password, signUp } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { linkEmailedTo, newEmail } from './mail';
import { addPark } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Onboarded Contributors create Parks at /parks/new and edit a Park's name and Country in place on its sheet. See
// docs/agents/design.md, "Editing in place"

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const sheet = (page: Page) => page.getByRole('main');
const heading = (page: Page) => sheet(page).getByRole('heading', { level: 1 });
/** A section of the sheet by its title, e.g. "Name History". */
const section = (page: Page, title: string) =>
    sheet(page).locator('section', { has: page.getByRole('heading', { level: 2, name: new RegExp(`^${title}`) }) });
const countryFact = (page: Page) => sheet(page).getByRole('definition');

async function newPark(name = 'Editable Park'): Promise<Park> {
    return addPark({ name, country: 'GB', name_history: [{ name: 'Old Fields', first_used: '1924' }] });
}

/** Opens `park`'s page as someone onboarded. */
async function editing(page: Page, park: Park) {
    await onboard(page, newEmail());
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('button', { name: 'Edit name' })).toBeVisible();
}

/** Picks the first country matching `typed` in the combobox `name`. */
async function chooseCountry(page: Page, name: string, typed: string) {
    await sheet(page).getByRole('combobox', { name }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
}

test('an onboarded Contributor creates a Park and lands on its page', async ({ page }) => {
    await onboard(page, newEmail());
    await header(page).getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'New Park' }).click();
    await expect(page).toHaveURL('/parks/new');
    await expectShell(page);
    const form = page.getByRole('form', { name: 'New Park' });
    const name = `Created Park ${crypto.randomUUID().slice(0, 8)}`;
    await form.getByLabel('Name').fill(name);
    await chooseCountry(page, 'Country', 'fran');
    await form.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Operating' }).click();
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(page).toHaveURL(/\/parks\/[0-9a-f-]{36}-created-park-/);
    await expect(heading(page)).toHaveText(name);
    await expect(countryFact(page)).toContainText('France');
    await expect(section(page, 'Status History')).toContainText('Operating');
    await expect(section(page, 'Name History').getByRole('row')).toHaveCount(2);
});

test('a blank name and a missing Country show errors beside them', async ({ page }) => {
    await onboard(page, newEmail());
    await page.goto('/parks/new');
    const form = page.getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name').fill('   ');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByLabel('Name')).toHaveAccessibleDescription(/Enter the Park’s name\./);
    await expect(page).toHaveURL('/parks/new');

    await form.getByLabel('Name').fill('Nowhere Park');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('combobox', { name: 'Country' })).toHaveAccessibleDescription(
        'Choose the Park’s country.',
    );
    await expect(form.getByLabel('Name')).not.toHaveAccessibleDescription(/Enter the Park’s name/);
    await expect(page).toHaveURL('/parks/new');
});

test('"It was renamed" adds a Name History entry, prefilled with the current name', async ({ page }) => {
    const park = await newPark();
    await editing(page, park);
    await sheet(page).getByRole('button', { name: 'Edit name' }).click();
    await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
    const form = sheet(page).getByRole('form', { name: 'Rename' });
    // The current name, struck through, beside the new one
    await expect(form.getByRole('deletion')).toHaveText(`Currently ${park.name}`);
    await expect(form.getByLabel('New name')).toHaveValue(park.name);
    await expect(form.getByLabel('New name')).toBeFocused();
    await form.getByLabel('New name').fill(`${park.name} Resort`);
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(heading(page)).toHaveText(`${park.name} Resort`);
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('button', { name: 'Edit name' })).toBeFocused();
    const rows = section(page, 'Name History').getByRole('row');
    await expect(rows).toHaveCount(4);
    await expect(rows.nth(2)).toContainText(park.name);
    await expect(rows.nth(3)).toContainText(`${park.name} Resort`);
    await expect(page).toHaveURL(`/parks/${parkParam(park)}`);
});

test('"Fix a mistake" corrects the last Name History entry', async ({ page }) => {
    const park = await newPark('Misspelt Prak');
    await editing(page, park);
    await sheet(page).getByRole('button', { name: 'Edit name' }).click();
    await sheet(page).getByRole('button', { name: 'Fix a mistake' }).click();
    const form = sheet(page).getByRole('form', { name: 'Fix the name' });
    await form.getByLabel('Name').fill(park.name.replace('Prak', 'Park'));
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(heading(page)).toHaveText(park.name.replace('Prak', 'Park'));
    const rows = section(page, 'Name History').getByRole('row');
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(1)).toContainText('Old Fields');
    await expect(rows.nth(2)).toContainText(park.name.replace('Prak', 'Park'));
});

test('a blank name shows its error beside the name, and saves nothing', async ({ page }) => {
    const park = await newPark();
    await editing(page, park);
    await sheet(page).getByRole('button', { name: 'Edit name' }).click();
    await sheet(page).getByRole('button', { name: 'Fix a mistake' }).click();
    const form = sheet(page).getByRole('form', { name: 'Fix the name' });
    await form.getByLabel('Name').fill('');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByLabel('Name')).toHaveAccessibleDescription(/Enter the Park’s name\./);
    await form.getByRole('button', { name: 'Cancel' }).click();
    await expect(heading(page)).toHaveText(park.name);
    await expect(sheet(page).getByRole('button', { name: 'Edit name' })).toBeFocused();
});

test('changing the country updates the sheet in place', async ({ page }) => {
    const park = await newPark();
    await editing(page, park);
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await expect(form.getByRole('deletion')).toHaveText('Currently United Kingdom');
    await expect(form.getByRole('combobox', { name: 'New country' })).toBeFocused();
    await chooseCountry(page, 'New country', 'irel');
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(form).toBeHidden();
    await expect(countryFact(page)).toHaveText('Ireland');
    await expect(page).toHaveURL(`/parks/${parkParam(park)}`);
    // Saved, not only shown
    await page.reload();
    await expect(countryFact(page)).toHaveText('Ireland');
});

test('signed-out visitors see no pencils or New Park, and /parks/new goes to sign-in and back', async ({ page }) => {
    const park = await newPark();
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(heading(page)).toHaveText(park.name);
    // Hydrated, so any pencil would be showing by now
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();
    await expect(sheet(page).getByRole('button', { name: /^Edit/ })).toHaveCount(0);
    await expect(page.getByRole('link', { name: 'New Park' })).toHaveCount(0);

    const email = newEmail();
    await onboard(page, email);
    await header(page).getByRole('button', { name: 'Sign out' }).click();
    await expect(header(page).getByRole('link', { name: 'Sign in' })).toBeVisible();

    await page.goto('/parks/new');
    await expect(page).toHaveURL('/sign-in?redirect=%2Fparks%2Fnew');
    const signInForm = page.getByRole('form', { name: 'Sign in' });
    await signInForm.getByLabel('Email').fill(email);
    await signInForm.getByLabel('Password').fill(password);
    await signInForm.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL('/parks/new');
    await expect(page.getByRole('form', { name: 'New Park' })).toBeVisible();
});

test('someone who has not onboarded is sent to the welcome page from /parks/new', async ({ page }) => {
    const email = newEmail();
    await signUp(page, email);
    await page.goto(await linkEmailedTo(email));
    await expect(page).toHaveURL(/\/welcome/);
    await page.goto('/parks/new');
    await expect(page).toHaveURL('/welcome?redirect=%2Fparks%2Fnew');
    await expect(page.getByRole('link', { name: 'New Park' })).toHaveCount(0);
});

for (const colorScheme of ['light', 'dark'] as const) {
    for (const width of [1280, 320]) {
        test.describe(`in ${colorScheme} at ${width}px`, () => {
            test.use({ colorScheme, viewport: { width, height: 800 } });

            test('passes axe with a fact being edited', async ({ page }) => {
                const park = await newPark();
                await editing(page, park);
                await sheet(page).getByRole('button', { name: 'Edit name' }).click();
                await expectAccessible(page);
                await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
                await sheet(page).getByRole('button', { name: 'Edit country' }).click();
                await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeVisible();
                await expectAccessible(page);
            });

            test('passes axe fixing a mistake in the name', async ({ page }) => {
                const park = await newPark();
                await editing(page, park);
                await sheet(page).getByRole('button', { name: 'Edit name' }).click();
                await sheet(page).getByRole('button', { name: 'Fix a mistake' }).click();
                await expect(sheet(page).getByRole('form', { name: 'Fix the name' })).toBeVisible();
                await expectAccessible(page);
            });

            test('passes axe on /parks/new, with its errors showing', async ({ page }) => {
                await onboard(page, newEmail());
                await page.goto('/parks/new');
                const form = page.getByRole('form', { name: 'New Park' });
                await expect(form.getByRole('button', { name: 'Save' })).toBeVisible();
                await expectAccessible(page);
                await form.getByRole('button', { name: 'Save' }).click();
                await expect(form.getByLabel('Name')).toHaveAccessibleDescription(/Enter the Park’s name\./);
                // The pointer stays on Save after the click, so axe would judge the shared Button's hover colour, not this page
                await page.mouse.move(0, 0);
                await expectAccessible(page);
                // Never wider than the screen
                expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
            });
        });
    }
}
