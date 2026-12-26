import type { Page } from '@playwright/test';
import { setUniqueClientIp } from './account';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell, shown } from './expectations';
import { heading, section, sheet } from './park-sheet';

async function createResort(page: Page, name: string) {
    await page.goto('/resorts/new');
    const form = sheet(page).getByRole('form', { name: 'New Resort' });
    await form.getByRole('textbox', { name: 'Name', exact: true }).fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('Norway');
    await page.getByRole('option', { name: 'Norway', exact: true }).click();
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(heading(page)).toHaveText(name);
}

test('a Moderator removes a District and its old URL returns 410', async ({ page }) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'moderator');
    const suffix = crypto.randomUUID().slice(0, 8);
    await createResort(page, `Hollowmere Resort ${suffix}`);
    const resortPath = new URL(page.url()).pathname;
    await section(page, 'Districts').getByRole('link', { name: 'Add a District' }).click();
    const form = sheet(page).getByRole('form', { name: 'New District' });
    const name = `Lakeside District ${suffix}`;
    await form.getByRole('textbox', { name: 'Name', exact: true }).fill(name);
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(heading(page)).toHaveText(name);
    const districtPath = new URL(page.url()).pathname;

    const trigger = sheet(page).getByRole('button', { name: 'Remove District' });
    const dialog = page.getByRole('alertdialog', { name: 'Remove this District?' });
    await trigger.click();
    await shown(dialog);
    await expectAccessible(page);
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(trigger).toBeFocused();
    await trigger.click();
    await dialog.getByRole('textbox', { name: 'Public reason (optional)' }).fill('Duplicate District');
    await dialog.getByRole('button', { name: 'Remove District' }).click();
    await expect(page).toHaveURL('/review?tab=recent');

    const response = await page.goto(districtPath);
    expect(response?.status()).toBe(410);
    await expect(heading(page)).toHaveText('District removed');
    await expect(section(page, 'Revisions').getByText('Duplicate District', { exact: false })).toBeVisible();
    await expect(section(page, 'Revisions').getByRole('listitem')).toContainText(/rejected/i);
    await expectShell(page);
    await page.emulateMedia({ colorScheme: 'light' });
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expectAccessible(page);
    await page.goto(resortPath);
    await expect(section(page, 'Districts').getByText('No Districts yet.')).toBeVisible();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`a Contributor adds and edits a District from its Resort in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await setUniqueClientIp(page);
        await signInContributor(page, 'trusted_contributor');
        const suffix = crypto.randomUUID().slice(0, 8);
        const resort = `Hollowmere Resort ${suffix}`;
        const name = `Lakeside District ${suffix}`;
        await createResort(page, resort);

        const districts = section(page, 'Districts');
        await expect(districts.getByText('No Districts yet.')).toBeVisible();
        await expectShell(page);
        await expectAccessible(page);
        await districts.getByRole('link', { name: 'Add a District' }).click();
        await expect(heading(page)).toHaveText('New District');
        await expectShell(page);
        await expectAccessible(page);
        const form = sheet(page).getByRole('form', { name: 'New District' });
        const nameField = form.getByRole('textbox', { name: 'Name', exact: true });
        await form.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(nameField).toHaveAccessibleDescription(/A District needs at least one name/);
        await expectAccessible(page);
        await nameField.fill(name);
        await form.getByRole('combobox', { name: 'Status' }).click();
        await page.getByRole('option', { name: 'Operating', exact: true }).click();
        await form.getByRole('button', { name: 'Save', exact: true }).click();
        const districtUrl = new RegExp(`/districts/[0-9a-f-]{36}-lakeside-district-${suffix}$`);
        await expect(page).toHaveURL(districtUrl);
        await expect(heading(page)).toHaveText(name);
        await expect(section(page, 'Status History').getByRole('cell', { name: 'Operating' })).toBeVisible();
        await expectShell(page);
        await expectAccessible(page);

        await sheet(page).getByRole('link', { name: resort }).click();
        const districtLink = districts.getByRole('link', { name });
        await expect(districtLink).toHaveAttribute('href', districtUrl);
        await expectAccessible(page);
        await districtLink.click();
        await expect(heading(page)).toHaveText(name);
        await expect(sheet(page).getByRole('button', { name: 'Remove District' })).toHaveCount(0);

        await sheet(page).getByRole('button', { name: 'Edit name', exact: true }).click();
        await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
        const rename = sheet(page).getByRole('form', { name: 'Rename' });
        const renamed = `Renamed District ${suffix}`;
        await rename.getByLabel('New name').fill(renamed);
        await expectAccessible(page);
        await rename.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(heading(page)).toHaveText(renamed);
        await expect(section(page, 'Name History').getByRole('cell', { name, exact: true })).toBeVisible();
        await expect(section(page, 'Revisions').getByRole('listitem')).toHaveCount(2);
        await expect(section(page, 'Revisions').getByRole('listitem')).toHaveText([
            /Saved .*accepted/i,
            /Saved .*accepted/i,
        ]);
        await expectAccessible(page);
    });
}
