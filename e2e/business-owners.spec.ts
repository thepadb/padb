import type { Page } from '@playwright/test';
import { setUniqueClientIp } from './account';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible } from './expectations';
import { heading, section, sheet } from './park-sheet';

async function saveNamed(page: Page, label: string, name: string) {
    const form = sheet(page).getByRole('form', { name: `New ${label}` });
    await form.getByRole('textbox', { name: 'Name', exact: true }).fill(name);
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(heading(page)).toHaveText(name);
}

test('Hotel and District sheets list their Restaurants and Shops and owners can be changed', async ({ page }) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'moderator');
    const suffix = crypto.randomUUID().slice(0, 8);
    const resort = `Waterside Resort ${suffix}`;
    const hotel = `Waterside Hotel ${suffix}`;
    const district = `Waterside District ${suffix}`;
    await page.goto('/resorts/new');
    const form = sheet(page).getByRole('form', { name: 'New Resort' });
    await form.getByRole('combobox', { name: 'Country' }).fill('Norway');
    await page.getByRole('option', { name: 'Norway', exact: true }).click();
    await saveNamed(page, 'Resort', resort);
    const resortPath = new URL(page.url()).pathname;

    await section(page, 'Districts').getByRole('link', { name: 'Add a District' }).click();
    await saveNamed(page, 'District', district);
    const districtPath = new URL(page.url()).pathname;
    await expect(section(page, 'Shops')).toContainText('No Shops yet.');
    await section(page, 'Shops').getByRole('link', { name: 'Add Shop' }).click();
    await expectAccessible(page);
    const shop = `Gift Shop ${suffix}`;
    await saveNamed(page, 'Shop', shop);
    await section(page, 'Details').getByRole('link', { name: district }).click();
    await expect(section(page, 'Shops').getByRole('link', { name: shop })).toBeVisible();
    await expectAccessible(page);

    await page.goto(resortPath);
    await section(page, 'Hotels').getByRole('link', { name: 'Add a Hotel' }).click();
    await saveNamed(page, 'Hotel', hotel);
    await expect(section(page, 'Restaurants')).toContainText('No Restaurants yet.');
    await section(page, 'Restaurants').getByRole('link', { name: 'Add Restaurant' }).click();
    await expectAccessible(page);
    const restaurant = `Harbour Café ${suffix}`;
    await saveNamed(page, 'Restaurant', restaurant);
    const details = section(page, 'Details');
    await expect(details.getByRole('link', { name: hotel })).toBeVisible();
    await details.getByRole('button', { name: 'Edit details' }).click();
    await details.getByRole('combobox', { name: 'Owner' }).click();
    await page.getByRole('option', { name: `${district} (District)` }).click();
    await expect(details.getByRole('combobox', { name: 'Area' })).toHaveCount(0);
    await expectAccessible(page);
    await details.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(details.getByRole('link', { name: district })).toBeVisible();
    await details.getByRole('link', { name: district }).click();
    await expect(page).toHaveURL(new RegExp(districtPath.slice(0, '/districts/'.length + 36)));
    await expect(section(page, 'Restaurants').getByRole('link', { name: restaurant })).toBeVisible();
    await expect(section(page, 'Shops').getByRole('link', { name: shop })).toBeVisible();
    await sheet(page).getByRole('button', { name: 'Remove District' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Remove this District?' });
    await dialog.getByRole('button', { name: 'Remove District' }).click();
    await expect(dialog.getByText(/still has Restaurants and Shops/)).toBeVisible();
    await expectAccessible(page);
});
