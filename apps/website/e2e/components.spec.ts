import { expect, type Page, test } from '@playwright/test';
import { expectAccessible, expectShell } from './expectations';

// The components page, development only: the form components Accounts builds on, in a sample form.

const sheet = (page: Page) => page.getByRole('main');
const form = (page: Page) => sheet(page).getByRole('form', { name: 'Sample Park' });
const country = (page: Page) => form(page).getByRole('combobox', { name: 'Country' });
const countryOptions = (page: Page) => page.getByRole('listbox').getByRole('option');

/** Goes to the page once it has hydrated, so the form does something when used. */
async function goHydrated(page: Page) {
    await page.goto('/dev/components');
    await expect(form(page).getByRole('button', { name: 'Check' })).toBeVisible();
}

test('sits inside the shell and shows each component', async ({ page }) => {
    await goHydrated(page);
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'Components' })).toBeVisible();
    await expect(sheet(page).getByRole('heading', { level: 2 })).toHaveText([
        'Button',
        'Field and text input',
        'Select',
        'Country combobox',
    ]);
    await expectShell(page);
});

test('a field is described by its description', async ({ page }) => {
    await goHydrated(page);
    await expect(form(page).getByRole('textbox', { name: 'Original Name' })).toHaveAccessibleDescription(
        'Leave blank if it’s the same as the name.',
    );
});

test('the country combobox filters as you type', async ({ page }) => {
    await goHydrated(page);
    await country(page).fill('united k');
    await expect(countryOptions(page)).toHaveCount(1);
    await expect(countryOptions(page)).toHaveAccessibleName('United Kingdom');
    await country(page).fill('zzz');
    await expect(page.getByText('No country found.')).toBeVisible();
});

test('the country combobox works with only a keyboard', async ({ page }) => {
    await goHydrated(page);
    await form(page).getByRole('textbox', { name: 'Name', exact: true }).fill('Keyboard Park');
    // Past Original Name to Status, then on to Country
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('option', { name: 'Operating' })).toBeVisible();
    await page.keyboard.type('Op');
    await expect(page.getByRole('option', { name: 'Operating' })).toBeFocused();
    await page.keyboard.press('Enter');
    // Focus only returns to the trigger once the list has closed
    await expect(page.getByRole('listbox')).toBeHidden();
    const status = form(page).getByRole('combobox', { name: 'Status' });
    await expect(status).toHaveText('Operating');
    await expect(status).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(country(page)).toBeFocused();
    await page.keyboard.type('fra');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(country(page)).toHaveValue('France');
    await expect(page.getByRole('listbox')).toBeHidden();
    await page.keyboard.press('Tab');
    await expect(form(page).getByRole('button', { name: 'Check' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(form(page).getByRole('status')).toHaveText(
        'Looks good: Keyboard Park, operating, in FR. Nothing was saved.',
    );
});

test('the select chooses a Status by keyboard', async ({ page }) => {
    await goHydrated(page);
    const status = form(page).getByRole('combobox', { name: 'Status' });
    await status.focus();
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: 'Closed' }).press('Enter');
    await expect(status).toHaveText('Closed');
});

test('errors show on their fields, linked for assistive technology', async ({ page }) => {
    await goHydrated(page);
    await form(page).getByRole('button', { name: 'Check' }).click();
    const name = form(page).getByRole('textbox', { name: 'Name', exact: true });
    await expect(name).toHaveAccessibleDescription('Enter the Park’s name.');
    await expect(country(page)).toHaveAccessibleDescription('Choose the country the Park is in.');
    await expect(form(page).getByRole('combobox', { name: 'Status' })).toHaveAccessibleDescription(
        'What the Park is doing now. Choose the Park’s Status.',
    );
    await expect(form(page).getByRole('status')).toBeEmpty();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`passes axe in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await expectAccessible(page);
    });

    test(`passes axe with errors shown in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await form(page).getByRole('button', { name: 'Check' }).click();
        await expectAccessible(page);
    });

    // Only the list: while it is open, Base UI hides the rest of the page from assistive technology
    test(`passes axe with the combobox open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await country(page).fill('uni');
        await page.keyboard.press('ArrowDown');
        await expect(countryOptions(page).first()).toBeVisible();
        await expectAccessible(page, '[role="listbox"]');
    });
}
