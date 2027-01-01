import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { expectAccessible, expectShell, shown } from './expectations';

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
        'Terms dialog',
        'Ban',
        'API key blocks',
        'Role',
        'Review standing',
        'Avatar and Dropdown Menu',
        'Preview Card',
        'Delete account',
        'Tabs',
        'Field and text input',
        'Select',
        'Country combobox',
        'Partial Date picker',
        'Checkbox',
    ]);
    await expectShell(page);
});

const example = (page: Page, title: string) =>
    sheet(page).locator('section', { has: page.getByRole('heading', { level: 2, name: title, exact: true }) });

test('Ban asks first in an alert dialog, then shows the ban and Unban', async ({ page }) => {
    await goHydrated(page);
    const ban = example(page, 'Ban').getByRole('button', { name: 'Ban sample_vandal', exact: true });
    await ban.click();
    const dialog = page.getByRole('alertdialog', { name: 'Ban sample_vandal?' });
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(ban).toBeFocused();
    await ban.click();
    await dialog.getByRole('button', { name: 'Ban', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(example(page, 'Ban').getByRole('status')).toHaveText(
        'sample_vandal is banned. Their next save will be refused.',
    );
    await expect(example(page, 'Ban')).toContainText('Banned on 3 December 2026 by system.');
    await example(page, 'Ban').getByRole('button', { name: 'Unban sample_vandal' }).click();
    await expect(example(page, 'Ban')).toContainText('Not banned.');
    await expect(ban).toBeVisible();
});

test('Block asks first about an API key, then marks it Blocked and offers Unblock', async ({ page }) => {
    await goHydrated(page);
    const keys = example(page, 'API key blocks');
    const block = keys.getByRole('button', { name: 'Block Sample app (padb_Sample1)', exact: true });
    await block.click();
    const dialog = page.getByRole('alertdialog', { name: 'Block Sample app?' });
    await dialog.getByRole('button', { name: 'Block key' }).click();
    await expect(dialog).toBeHidden();
    await expect(keys.getByRole('listitem')).toContainText('Blocked');
    await keys.getByRole('button', { name: 'Unblock Sample app (padb_Sample1)' }).click();
    await expect(block).toBeFocused();
    await expect(keys.getByRole('status')).toHaveText('Sample app is no longer blocked.');
});

test('Role raises at once, but asks first in an alert dialog before lowering, focus back on the select', async ({
    page,
}) => {
    await goHydrated(page);
    const role = example(page, 'Role');
    const select = role.getByRole('combobox', { name: 'Role' });
    await expect(select).toHaveText('Moderator');
    await select.click();
    await page.getByRole('option', { name: 'Admin' }).click();
    await expect(role.getByRole('status')).toHaveText(
        'sample_editor is now an Admin. It takes effect from their next request.',
    );
    await expect(select).toHaveText('Admin');
    await expect(role).toContainText('Role changed on 3 December 2026 by system.');

    await select.click();
    await page.getByRole('option', { name: 'Trusted Contributor' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Make sample_editor a Trusted Contributor?' });
    await expect(dialog).toContainText(
        'They can no longer change roles, Accept Revisions, Remove or Merge records, or ban accounts, from their next request.',
    );
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(select).toBeFocused();
    await expect(select).toHaveText('Admin');

    await select.click();
    await page.getByRole('option', { name: 'Trusted Contributor' }).click();
    await dialog.getByRole('button', { name: 'Lower role' }).click();
    await expect(dialog).toBeHidden();
    await expect(select).toBeFocused();
    await expect(select).toHaveText('Trusted Contributor');
    await expect(role.getByRole('status')).toHaveText(
        'sample_editor is now a Trusted Contributor. It takes effect from their next request.',
    );
});

test('Promote changes the standing at once, but Demote asks first in an alert dialog', async ({ page }) => {
    await goHydrated(page);
    const standing = example(page, 'Review standing');
    await expect(standing).toContainText('In review. Their saves are Pending until they pass.');
    await standing.getByRole('button', { name: 'Promote sample_newcomer' }).click();
    await expect(standing.getByRole('status')).toHaveText(
        'sample_newcomer has passed review. Their next save goes live; any Pending Revisions stay Pending.',
    );
    await expect(standing).toContainText('Passed review. Their saves go live.');

    const demote = standing.getByRole('button', { name: 'Demote sample_newcomer' });
    await demote.click();
    const dialog = page.getByRole('alertdialog', { name: 'Demote sample_newcomer?' });
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(demote).toBeFocused();
    await demote.click();
    await dialog.getByRole('button', { name: 'Demote', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(standing.getByRole('status')).toHaveText(
        'sample_newcomer is demoted. Their next save will be Pending.',
    );
    await expect(standing.getByRole('button', { name: 'Promote sample_newcomer' })).toBeVisible();
});

test('the terms dialog opens and returns focus after accepting or cancelling', async ({ page }) => {
    await goHydrated(page);
    const trigger = page.getByRole('button', { name: 'Ask for the new terms' });
    const dialog = page.getByRole('dialog', { name: 'The contributor terms have changed' });
    const closeWith = async (name: string) => {
        await trigger.click();
        await expect(dialog).toBeVisible();
        await dialog.getByRole('button', { name }).click();
        await expect(dialog).toBeHidden();
        await expect(trigger).toBeFocused();
    };
    await closeWith('Accept and continue');
    await closeWith('Cancel');
});

test('the dropdown menu opens by keyboard, moves with the arrows, and Escape gives focus back', async ({ page }) => {
    await goHydrated(page);
    const trigger = sheet(page).getByRole('button', { name: 'Open menu' });
    await trigger.focus();
    await page.keyboard.press('Enter');
    const menu = page.getByRole('menu');
    await expect(menu).toBeVisible();
    await expect(menu).not.toHaveAttribute('data-starting-style');
    await expect(menu.getByRole('menuitem')).toHaveText(['Settings', 'Sign out']);
    await expect(menu.getByRole('menuitem', { name: 'Settings' })).toBeFocused();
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
    // The Pending panel stays in the DOM until its exit transition ends.
    await expect(sheet(page).getByRole('tabpanel')).toHaveCount(1);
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
    await expect(page.getByRole('group', { name: 'United Kingdom' }).getByRole('option')).toHaveText([
        /England$/,
        /Northern Ireland$/,
        /Scotland$/,
        /Wales$/,
    ]);
    await expect(countryOptions(page)).toHaveCount(4);
    await country(page).fill('scot');
    await expect(countryOptions(page)).toHaveCount(1);
    await expect(countryOptions(page)).toHaveAccessibleName('Scotland');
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
    // Past the date picker and checkbox to Check
    await page.keyboard.press('Tab');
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

test.describe('the Partial Date picker', () => {
    const picker = (page: Page) => form(page).getByRole('button', { name: /^Opened/ });
    const dialog = (page: Page) => page.getByRole('dialog');
    const saved = (page: Page) => sheet(page).getByText('Partial Date:');

    /** Opens the picker and reaches 1994 through the decades: the years open on this decade, in this century. */
    async function chooseYear(page: Page) {
        await picker(page).click();
        await dialog(page)
            .getByRole('button', { name: /s, choose a decade$/ })
            .click();
        await expect(dialog(page).getByRole('group', { name: /^Decades from/ })).toBeVisible();
        // From this century, the 2000s
        await dialog(page).getByRole('button', { name: 'Earlier century' }).click();
        await dialog(page).getByRole('button', { name: '1990s', exact: true }).click();
        await expect(dialog(page).getByRole('group', { name: 'Years in the 1990s' })).toBeVisible();
        await dialog(page).getByRole('button', { name: '1994', exact: true }).click();
    }

    async function chooseDay(page: Page) {
        await chooseYear(page);
        await dialog(page).getByRole('button', { name: 'July' }).click();
        await dialog(page).getByRole('button', { name: '4 July 1994', exact: true }).click();
    }

    const save = (page: Page) => dialog(page).getByRole('button', { name: 'Save' }).click();

    test('is labelled and described by its field', async ({ page }) => {
        await goHydrated(page);
        await expect(picker(page)).toHaveAccessibleName('Opened Choose a date');
        await expect(picker(page)).toHaveAccessibleDescription('Save at the year, month or day you know.');
    });

    test('saves a year', async ({ page }) => {
        await goHydrated(page);
        await chooseYear(page);
        await expect(dialog(page).getByRole('heading', { name: 'Choose a month, or save' })).toBeVisible();
        await save(page);
        await expect(dialog(page)).toBeHidden();
        await expect(picker(page)).toHaveAccessibleName('Opened 1994');
        await expect(saved(page)).toHaveText('Partial Date: 1994');
    });

    test('saves a month', async ({ page }) => {
        await goHydrated(page);
        await chooseYear(page);
        await dialog(page).getByRole('button', { name: 'July' }).click();
        await expect(dialog(page).getByRole('heading', { name: 'Choose a day, or save' })).toBeVisible();
        await save(page);
        await expect(picker(page)).toHaveAccessibleName('Opened July 1994');
        await expect(saved(page)).toHaveText('Partial Date: 1994-07');
    });

    test('saves a day, which the form submits', async ({ page }) => {
        await goHydrated(page);
        await chooseDay(page);
        await expect(
            dialog(page).getByRole('button', { name: '4 July 1994', exact: true, pressed: true }),
        ).toBeVisible();
        await save(page);
        await expect(picker(page)).toHaveAccessibleName('Opened 4 July 1994');
        await expect(saved(page)).toHaveText('Partial Date: 1994-07-04');
        await form(page).getByRole('textbox', { name: 'Name', exact: true }).fill('Dated Park');
        await form(page).getByRole('combobox', { name: 'Status' }).click();
        await page.getByRole('option', { name: 'Operating' }).click();
        await country(page).fill('fra');
        await countryOptions(page).first().click();
        await form(page).getByRole('button', { name: 'Check' }).click();
        await expect(form(page).getByRole('status')).toHaveText(
            'Looks good: Dated Park, operating, in FR. Opened: 1994-07-04. Nothing was saved.',
        );
    });

    test('opens on the saved date, and keeps it when closed without saving', async ({ page }) => {
        await goHydrated(page);
        await chooseDay(page);
        await save(page);
        await picker(page).click();
        await expect(
            dialog(page).getByRole('button', { name: '4 July 1994', exact: true, pressed: true }),
        ).toBeVisible();
        await dialog(page).getByRole('button', { name: 'Clear' }).click();
        await page.keyboard.press('Escape');
        await expect(dialog(page)).toBeHidden();
        await expect(saved(page)).toHaveText('Partial Date: 1994-07-04');
    });

    test('clicking a trail part removes it and anything finer', async ({ page }) => {
        await goHydrated(page);
        await chooseDay(page);
        await dialog(page).getByRole('button', { name: 'Remove July' }).click();
        await expect(dialog(page).getByRole('button', { name: /^Remove/ })).toHaveText(['1994']);
        await expect(dialog(page).getByRole('group', { name: 'Months' })).toBeVisible();
        await dialog(page).getByRole('button', { name: 'Remove 1994' }).click();
        await expect(dialog(page).getByRole('button', { name: /^Remove/ })).toHaveCount(0);
        await expect(dialog(page).getByText('No date yet')).toBeVisible();
        // The years open where the removed one was
        await expect(dialog(page).getByRole('group', { name: 'Years in the 1990s' })).toBeVisible();
    });

    test('Clear empties it, and saving that leaves no date', async ({ page }) => {
        await goHydrated(page);
        await chooseYear(page);
        await save(page);
        await picker(page).click();
        await dialog(page).getByRole('button', { name: 'Clear' }).click();
        await expect(dialog(page).getByText('No date yet')).toBeVisible();
        await expect(dialog(page).getByRole('button', { name: 'Clear' })).toBeDisabled();
        await save(page);
        await expect(picker(page)).toHaveAccessibleName('Opened Choose a date');
        await expect(saved(page)).toHaveText('Partial Date: none');
    });

    test('Undo steps back through every change, a Clear included', async ({ page }) => {
        await goHydrated(page);
        const undo = dialog(page).getByRole('button', { name: 'Undo' });
        const trail = dialog(page).getByRole('button', { name: /^Remove/ });
        await picker(page).click();
        await expect(undo).toBeDisabled();
        await page.keyboard.press('Escape');
        await chooseYear(page);
        await dialog(page).getByRole('button', { name: 'July' }).click();
        await dialog(page).getByRole('button', { name: 'Clear' }).click();
        await undo.click();
        await expect(trail).toHaveText(['July', '1994']);
        await undo.click();
        await expect(trail).toHaveText(['1994']);
        await undo.click();
        await expect(trail).toHaveCount(0);
        await expect(undo).toBeDisabled();
    });

    test('the year grid zooms out to decades and back', async ({ page }) => {
        await goHydrated(page);
        await picker(page).click();
        await dialog(page)
            .getByRole('button', { name: /s, choose a decade$/ })
            .click();
        const decades = dialog(page).getByRole('group', { name: /^Decades from/ });
        await expect(decades.getByRole('button')).toHaveCount(12);
        await expect(decades.getByRole('button').first()).toHaveText(/0s$/);
        await dialog(page).getByRole('button', { name: 'Earlier century' }).click();
        await expect(dialog(page).getByRole('group', { name: 'Decades from 1900 to 1999' })).toBeVisible();
        await dialog(page).getByRole('button', { name: '1950s', exact: true }).click();
        const years = dialog(page).getByRole('group', { name: 'Years in the 1950s' });
        // A year either side fills the grid
        await expect(years.getByRole('button')).toHaveText([
            '1949',
            '1950',
            '1951',
            '1952',
            '1953',
            '1954',
            '1955',
            '1956',
            '1957',
            '1958',
            '1959',
            '1960',
        ]);
        await dialog(page).getByRole('button', { name: 'Later decade' }).click();
        await expect(dialog(page).getByRole('group', { name: 'Years in the 1960s' })).toBeVisible();
    });

    test('reaches back to year 1 and no further', async ({ page }) => {
        await goHydrated(page);
        await picker(page).click();
        await dialog(page)
            .getByRole('button', { name: /s, choose a decade$/ })
            .click();
        const earlier = dialog(page).getByRole('button', { name: 'Earlier century' });
        // From this century back to the first, one at a time
        // biome-ignore lint/performance/noAwaitInLoops: each click waits on the one before
        for (let century = 2000; century > 0; century -= 100) await earlier.click();
        await expect(dialog(page).getByRole('group', { name: 'Decades from 0 to 99' })).toBeVisible();
        await expect(earlier).toBeDisabled();
        await expect(dialog(page).getByRole('button', { name: '-10s', exact: true })).toBeDisabled();
        await dialog(page).getByRole('button', { name: '0s', exact: true }).click();
        await expect(dialog(page).getByRole('button', { name: '0', exact: true })).toBeDisabled();
        await expect(dialog(page).getByRole('button', { name: 'Earlier decade' })).toBeDisabled();
        const firstYear = dialog(page).getByRole('button', { name: '1', exact: true });
        await dialog(page).getByRole('button', { name: 'Later decade' }).focus();
        await page.keyboard.press('Tab');
        await expect(firstYear).toBeFocused();
        await page.keyboard.press('End');
        await expect(dialog(page).getByRole('button', { name: '10', exact: true })).toBeFocused();
        await page.keyboard.press('Home');
        await expect(firstYear).toBeFocused();
        await page.keyboard.press('Enter');
        await save(page);
        await expect(picker(page)).toHaveAccessibleName('Opened 1');
        await expect(saved(page)).toHaveText('Partial Date: 0001');
    });

    // Its laid-out size, which the opening animation's scaling leaves alone
    const size = (page: Page) =>
        dialog(page).evaluate(element => ({
            width: (element as HTMLElement).offsetWidth,
            height: (element as HTMLElement).offsetHeight,
        }));

    test('stays the same size at every level', async ({ page }) => {
        await goHydrated(page);
        await picker(page).click();
        const sizes = [await size(page)];
        await dialog(page)
            .getByRole('button', { name: /s, choose a decade$/ })
            .click();
        sizes.push(await size(page));
        // Reopened at once, while still closing, it starts afresh on the years
        await page.keyboard.press('Escape');
        await chooseYear(page);
        sizes.push(await size(page));
        // February 1999 fills four weeks, August 1999 six
        await dialog(page).getByRole('button', { name: 'Remove 1994' }).click();
        await dialog(page).getByRole('button', { name: '1999', exact: true }).click();
        await dialog(page).getByRole('button', { name: 'February' }).click();
        sizes.push(await size(page));
        await dialog(page).getByRole('button', { name: 'Remove February' }).click();
        await dialog(page).getByRole('button', { name: 'August' }).click();
        await dialog(page).getByRole('button', { name: '31 August 1999', exact: true }).click();
        sizes.push(await size(page));
        const [first, ...rest] = sizes;
        expect(first.width).toBeGreaterThan(0);
        for (const size of rest) expect(size).toEqual(first);
    });

    test('works with only a keyboard', async ({ page }) => {
        await goHydrated(page);
        await country(page).focus();
        await page.keyboard.press('Tab');
        await expect(picker(page)).toBeFocused();
        await page.keyboard.press('Enter');
        // Opens on this year, then back to the decade heading to zoom out
        const thisYear = String(new Date().getFullYear());
        await expect(dialog(page).getByRole('button', { name: thisYear, exact: true })).toBeFocused();
        await page.keyboard.press('Shift+Tab');
        await page.keyboard.press('Shift+Tab');
        await expect(dialog(page).getByRole('button', { name: /s, choose a decade$/ })).toBeFocused();
        await page.keyboard.press('Enter');
        // This decade is picked out among the decades
        const thisDecade = `${thisYear.slice(0, 3)}0s`;
        await expect(dialog(page).getByRole('button', { name: thisDecade, exact: true })).toBeFocused();
        await page.keyboard.press('Shift+Tab');
        await page.keyboard.press('Shift+Tab');
        await expect(dialog(page).getByRole('button', { name: 'Earlier century' })).toBeFocused();
        await page.keyboard.press('Enter');
        await page.keyboard.press('Tab');
        await page.keyboard.press('Tab');
        // The 1890s to the 2000s: the last but one
        await page.keyboard.press('End');
        await page.keyboard.press('ArrowLeft');
        await expect(dialog(page).getByRole('button', { name: '1990s', exact: true })).toBeFocused();
        await page.keyboard.press('Enter');
        // The decade's first year, after the one before it
        await expect(dialog(page).getByRole('button', { name: '1989', exact: true })).toBeFocused();
        await page.keyboard.press('ArrowDown');
        await page.keyboard.press('ArrowRight');
        await expect(dialog(page).getByRole('button', { name: '1994', exact: true })).toBeFocused();
        await page.keyboard.press('Enter');
        await expect(dialog(page).getByRole('button', { name: 'January' })).toBeFocused();
        await page.keyboard.press('ArrowDown');
        await page.keyboard.press('ArrowDown');
        await expect(dialog(page).getByRole('button', { name: 'July' })).toBeFocused();
        await page.keyboard.press('Space');
        await expect(dialog(page).getByRole('button', { name: '1 July 1994', exact: true })).toBeFocused();
        await page.keyboard.press('ArrowRight');
        await page.keyboard.press('ArrowRight');
        await page.keyboard.press('ArrowRight');
        await page.keyboard.press('Enter');
        await expect(
            dialog(page).getByRole('button', { name: '4 July 1994', exact: true, pressed: true }),
        ).toBeVisible();
        // Back up the trail by keyboard: removing July moves focus to the months
        await dialog(page).getByRole('button', { name: 'Remove July' }).focus();
        await page.keyboard.press('Enter');
        await expect(dialog(page).getByRole('button', { name: 'January' })).toBeFocused();
        await page.keyboard.press('ArrowRight');
        await page.keyboard.press('Enter');
        await expect(dialog(page).getByRole('button', { name: '1 February 1994', exact: true })).toBeFocused();
        await page.keyboard.press('Tab');
        await expect(dialog(page).getByRole('button', { name: 'Clear' })).toBeFocused();
        await page.keyboard.press('Tab');
        await page.keyboard.press('Tab');
        await expect(dialog(page).getByRole('button', { name: 'Save' })).toBeFocused();
        await page.keyboard.press('Enter');
        await expect(dialog(page)).toBeHidden();
        await expect(picker(page)).toBeFocused();
        await expect(saved(page)).toHaveText('Partial Date: 1994-02');
    });
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`passes axe with the terms dialog open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await page.getByRole('button', { name: 'Ask for the new terms' }).click();
        await expect(page.getByRole('dialog', { name: 'The contributor terms have changed' })).toBeVisible();
        await expectAccessible(page);
    });

    test(`passes axe with the Partial Date picker open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await goHydrated(page);
        await form(page)
            .getByRole('button', { name: /^Opened/ })
            .click();
        await shown(page.getByRole('dialog'));
        await expectAccessible(page);
        await page
            .getByRole('dialog')
            .getByRole('button', { name: /s, choose a decade$/ })
            .click();
        await expectAccessible(page);
        await page.getByRole('dialog').getByRole('button', { name: /0s$/ }).first().click();
        await page
            .getByRole('dialog')
            .getByRole('group', { name: /^Years/ })
            .getByRole('button')
            .nth(1)
            .click();
        await page.getByRole('dialog').getByRole('button', { name: 'July' }).click();
        await page
            .getByRole('dialog')
            .getByRole('button', { name: /^4 July/ })
            .click();
        await expectAccessible(page);
    });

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
