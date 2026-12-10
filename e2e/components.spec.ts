import type { Locator, Page } from '@playwright/test';
import { expect, test } from '@playwright/test';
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
        'Avatar and Dropdown Menu',
        'Preview Card',
        'Delete account',
        'Tabs',
        'Field and text input',
        'Select',
        'Country combobox',
        'Checkbox',
    ]);
    await expectShell(page);
});

test('the dropdown menu opens by keyboard, moves with the arrows, and Escape gives focus back', async ({ page }) => {
    await goHydrated(page);
    const trigger = sheet(page).getByRole('button', { name: 'Open menu' });
    await trigger.focus();
    await page.keyboard.press('Enter');
    const menu = page.getByRole('menu');
    await expect(menu.getByRole('menuitem')).toHaveText(['Settings', 'Sign out']);
    await page.keyboard.press('ArrowDown');
    await expect(menu.getByRole('menuitem', { name: 'Sign out' })).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(menu).toBeHidden();
    await expect(trigger).toBeFocused();
});

test('tabs move with the arrows, each showing its own panel', async ({ page }) => {
    await goHydrated(page);
    const tabs = sheet(page).getByRole('tablist', { name: 'Revisions' });
    await tabs.getByRole('tab', { name: 'Pending' }).focus();
    await expect(sheet(page).getByRole('tabpanel')).toHaveText('Revisions awaiting review.');
    await page.keyboard.press('ArrowRight');
    await expect(tabs.getByRole('tab', { name: 'Recent' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(tabs.getByRole('tab', { name: 'Recent', selected: true })).toBeVisible();
    await expect(sheet(page).getByRole('tabpanel')).toHaveText('Revisions Accepted lately.');
});

test('a checkbox is named by its label, and ticked by clicking either', async ({ page }) => {
    await goHydrated(page);
    const seasonal = form(page).getByRole('checkbox', { name: 'Seasonal' });
    await expect(seasonal).toHaveAccessibleDescription('Runs during only part of the year.');
    await form(page).getByText('Seasonal', { exact: true }).click();
    await expect(seasonal).toBeChecked();
    await seasonal.click();
    await expect(seasonal).not.toBeChecked();
});

test('a field is described by its description', async ({ page }) => {
    await goHydrated(page);
    await expect(form(page).getByRole('textbox', { name: 'Original Name' })).toHaveAccessibleDescription(
        "Leave blank if it's the same as the name.",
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
    // Past the checkbox to Check
    await page.keyboard.press('Tab');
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
    await expect(name).toHaveAccessibleDescription("Enter the Park's name.");
    await expect(country(page)).toHaveAccessibleDescription('Choose the country the Park is in.');
    await expect(form(page).getByRole('combobox', { name: 'Status' })).toHaveAccessibleDescription(
        "What the Park is doing now. Choose the Park's Status.",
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

    test(`passes axe with the combobox open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await country(page).fill('uni');
        await page.keyboard.press('ArrowDown');
        await expect(countryOptions(page).first()).toBeVisible();
        await expectAccessible(page, '[role="listbox"]');
    });

    test(`passes axe with the Preview Card open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await sheet(page).getByRole('link', { name: 'Hollowmere Resort', exact: true }).hover();
        await shown(page.getByRole('group', { name: 'Preview of Hollowmere Resort' }));
        await expectAccessible(page);
    });

    test(`passes axe with the delete dialog open, refusing, in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await sheet(page).getByRole('button', { name: 'Delete account' }).click();
        const dialog = page.getByRole('alertdialog', { name: 'Delete your account?' });
        await dialog.getByRole('button', { name: 'Delete account' }).click();
        await expect(dialog.getByRole('link', { name: 'Sign in again' })).toBeVisible();
        await expect(dialog.getByRole('button', { name: 'Delete account' })).toBeHidden();
        await expectAccessible(page);
    });
}

async function shown(popup: Locator) {
    await expect(popup).toBeVisible();
    await popup.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
}

test.describe('the Preview Card', () => {
    const link = (page: Page, name: string) => sheet(page).getByRole('link', { name, exact: true });
    const card = (page: Page, name: string) => page.getByRole('group', { name: `Preview of ${name}` });

    test('opens on hover with the placeholder, name, status line, 3 children and how many more', async ({ page }) => {
        await goHydrated(page);
        await link(page, 'Hollowmere Resort').hover();
        const resort = card(page, 'Hollowmere Resort');
        await expect(resort).toBeVisible();
        await expect(resort.getByText('HR', { exact: true })).toBeVisible();
        await expect(resort.getByText('Hollowmere Resort', { exact: true })).toBeVisible();
        await expect(resort.getByText('Operating since May 1987')).toBeVisible();
        await expect(resort.getByRole('listitem')).toHaveText([
            'Hollowmere Adventure Park',
            'Hollowmere Water World',
            'The Lakeside Hotel',
            '+2 more',
        ]);
    });

    test('lists every child with none more when there are 3 or fewer', async ({ page }) => {
        await goHydrated(page);
        await link(page, 'Hollowmere Adventure Park').hover();
        const park = card(page, 'Hollowmere Adventure Park');
        await expect(park.getByText('Reopened 27 March 2004, originally opened May 1987')).toBeVisible();
        await expect(park.getByRole('listitem')).toHaveText(['The Lantern', 'Gullwing']);
    });

    test('hides the child list when there are no children', async ({ page }) => {
        await goHydrated(page);
        await link(page, 'Brackenfield Gardens').hover();
        const empty = card(page, 'Brackenfield Gardens');
        await expect(empty.getByText('Under construction since 2025')).toBeVisible();
        await expect(empty.getByRole('list')).toHaveCount(0);
    });

    test("shows a Ride's facts in place of children", async ({ page }) => {
        await goHydrated(page);
        await link(page, 'The Lantern').hover();
        const ride = card(page, 'The Lantern');
        await expect(ride.getByText('Refurbishing since April 2025, opened 1994')).toBeVisible();
        await expect(ride.getByRole('term')).toHaveText(['Park', 'Manufacturer', 'Category']);
        await expect(ride.getByRole('definition')).toHaveText(['Hollowmere Adventure Park', 'Vekoma', 'Coaster']);
    });

    test('Escape closes it after hovering', async ({ page }) => {
        await goHydrated(page);
        await link(page, 'Hollowmere Resort').hover();
        await expect(card(page, 'Hollowmere Resort')).toBeVisible();
        await page.keyboard.press('Escape');
        await expect(card(page, 'Hollowmere Resort')).toBeHidden();
    });

    test('opens when the link is focused by keyboard, and Escape closes it', async ({ page }) => {
        await goHydrated(page);
        await sheet(page).getByRole('button', { name: 'Open menu' }).focus();
        await page.keyboard.press('Tab');
        await expect(link(page, 'Hollowmere Resort')).toBeFocused();
        await expect(card(page, 'Hollowmere Resort')).toBeVisible();
        await page.keyboard.press('Escape');
        await expect(card(page, 'Hollowmere Resort')).toBeHidden();
        await expect(link(page, 'Hollowmere Resort')).toBeFocused();
    });

    test.describe('on touch', () => {
        test.use({ hasTouch: true });

        test('tapping opens no card', async ({ page }) => {
            await goHydrated(page);
            await page.evaluate(() =>
                document.addEventListener('click', event => event.preventDefault(), { capture: true }),
            );
            await link(page, 'Hollowmere Resort').tap();
            await page.waitForTimeout(1000);
            await expect(card(page, 'Hollowmere Resort')).toHaveCount(0);
            await expect(page).toHaveURL('/dev/components');
        });

        test('tapping follows the link', async ({ page }) => {
            await goHydrated(page);
            await link(page, 'Hollowmere Resort').tap();
            await expect(page).toHaveURL('/parks');
            await expect(page.getByRole('main').getByRole('heading', { level: 1, name: 'Parks' })).toBeVisible();
        });
    });
});
