import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell } from './expectations';
import { heading, section, sheet } from './park-sheet';
import { addPark } from './seed';

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(colorScheme, () => {
        test.use({ colorScheme });

        test('a Ride copies a Ride Model’s stats and keeps its own values', async ({ page }) => {
            const suffix = crypto.randomUUID().slice(0, 8);
            const manufacturer = `Foundry ${suffix}`;
            const model = `Inverted ${suffix}`;
            const ride = `Nemesis ${suffix}`;
            const park = await addPark({ name: `Park ${suffix}`, country: 'GB-ENG', areas: [{ name: 'Valley' }] });
            await signInContributor(page, 'trusted_contributor');
            await page.goto('/manufacturers/new');
            const makerForm = sheet(page).getByRole('form', { name: 'New Manufacturer' });
            await makerForm.getByLabel('Name', { exact: true }).fill(manufacturer);
            await makerForm.getByRole('button', { name: 'Save' }).click();
            await expect(heading(page)).toHaveText(manufacturer);
            const manufacturerUrl = page.url();

            await section(page, 'Ride Models').getByRole('link', { name: 'Add Ride Model' }).click();
            const modelForm = sheet(page).getByRole('form', { name: 'New Ride Model' });
            await expect(modelForm.getByRole('combobox', { name: 'Manufacturer' })).toHaveText(manufacturer);
            await modelForm.getByLabel('Name', { exact: true }).fill(model);
            await modelForm.getByRole('combobox', { name: 'Category' }).click();
            await page.getByRole('option', { name: 'Roller Coaster', exact: true }).click();
            await modelForm.getByLabel('Minimum height (cm)').fill('120');
            await modelForm.getByLabel('Maximum height (cm)').fill('200');
            await modelForm.getByLabel('Height (m)', { exact: true }).fill('61.3');
            await expectShell(page);
            await expectAccessible(page);
            await modelForm.getByRole('button', { name: 'Save' }).click();
            await expect(heading(page)).toHaveText(model);
            await expect(section(page, 'Rides')).toContainText('No Rides yet.');

            await page.goto(`/parks/${park.id}`);
            await section(page, 'In this Park').getByRole('button', { name: 'Add', exact: true }).click();
            await page.getByRole('menuitem', { name: 'Ride', exact: true }).click();
            const rideForm = sheet(page).getByRole('form', { name: 'New Ride' });
            await rideForm.getByLabel('Name', { exact: true }).fill(ride);
            await rideForm.getByRole('combobox', { name: 'Area' }).click();
            await page.getByRole('option', { name: 'Valley', exact: true }).click();
            await rideForm.getByRole('combobox', { name: 'Ride Model' }).click();
            await page.getByRole('option', { name: `${model} (${manufacturer})`, exact: true }).click();
            await expect(rideForm.getByRole('combobox', { name: 'Category' })).toHaveText('Roller Coaster');
            await expect(rideForm.getByRole('combobox', { name: 'Area' })).toHaveText('Valley');
            await expect(rideForm.getByLabel('Name', { exact: true })).toHaveValue(ride);
            await expect(rideForm.getByLabel('Minimum height (cm)')).toHaveValue('120');
            await expect(rideForm.getByLabel('Maximum height (cm)')).toHaveValue('200');
            await expect(rideForm.getByLabel('Height (m)', { exact: true })).toHaveValue('61.3');
            await rideForm.getByLabel('Minimum height (cm)').fill('135');
            await expectShell(page);
            await expectAccessible(page);
            await rideForm.getByRole('button', { name: 'Save' }).click();
            await expect(heading(page)).toHaveText(ride);
            await page.reload();
            const details = section(page, 'Details');
            await expect(details).toContainText('135 cm');
            await expect(details).toContainText('61.3 m');
            await expect(details).toContainText(park.name);
            await expect(details.getByRole('link', { name: manufacturer, exact: true })).toBeVisible();
            await expectShell(page);
            await expectAccessible(page);

            await details.getByRole('link', { name: model, exact: true }).click();
            await expect(heading(page)).toHaveText(model);
            await expect(details.getByRole('link', { name: manufacturer, exact: true })).toHaveAttribute(
                'href',
                new URL(manufacturerUrl).pathname,
            );
            await expect(details).toContainText('Roller Coaster');
            await expect(details).toContainText('120 cm');
            await expect(details).toContainText('200 cm');
            await expect(details).toContainText('61.3 m');
            await expect(section(page, 'Name History')).toContainText(model);
            await expect(section(page, 'Revisions')).toBeVisible();
            await expect(section(page, 'Rides').getByRole('link', { name: ride, exact: true })).toBeVisible();
            await expectShell(page);
            await expectAccessible(page);

            await details.getByRole('link', { name: manufacturer, exact: true }).click();
            await expect(heading(page)).toHaveText(manufacturer);
            await expect(section(page, 'Ride Models').getByRole('link', { name: model, exact: true })).toBeVisible();
            await expectShell(page);
            await expectAccessible(page);
        });
    });
}
