import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell } from './expectations';
import { heading, section, sheet } from './park-sheet';

async function addFromPark(page: Page, kind: 'Ride' | 'Show') {
    await section(page, 'In this Park').getByRole('button', { name: 'Add', exact: true }).click();
    await page.getByRole('menuitem', { name: kind, exact: true }).click();
}

async function createParkWithAreas(page: Page, parkName: string, areas: ReadonlyArray<string>): Promise<string> {
    await page.goto('/parks/new');
    const form = sheet(page).getByRole('form', { name: 'New Park' });
    await form.getByLabel('Name', { exact: true }).fill(parkName);
    await form.getByRole('combobox', { name: 'Country' }).fill('United Kingdom');
    await page.getByRole('option', { name: 'United Kingdom', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(parkName);
    if (areas.length > 0) {
        const areasSection = section(page, 'Areas');
        await areasSection.getByRole('button', { name: 'Edit Areas' }).click();
        const areaForm = areasSection.getByRole('form', { name: 'Edit the Areas' });
        await areas.reduce(async (prev, area) => {
            await prev;
            await areaForm.getByRole('button', { name: 'Add an Area' }).click();
            await areaForm.getByRole('textbox', { name: 'Name', exact: true }).last().fill(area);
        }, Promise.resolve());
        await areaForm.getByRole('button', { name: 'Save' }).click();
        await Promise.all(areas.map(area => expect(areasSection.getByText(area, { exact: true })).toBeVisible()));
    }
    return page.url();
}

test('a Trusted Contributor creates a Ride in an Area and edits it', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const parkName = `Towers ${crypto.randomUUID().slice(0, 8)}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Forbidden Valley', 'X-Sector']);
    await expectAccessible(page);

    // Add a Ride from the Park sheet.
    await addFromPark(page, 'Ride');
    await expect(heading(page)).toHaveText('New Ride');
    await expectAccessible(page);

    const rideName = `Nemesis ${crypto.randomUUID().slice(0, 8)}`;
    const form = sheet(page).getByRole('form', { name: 'New Ride' });
    await form.getByLabel('Name', { exact: true }).fill(rideName);
    await form.getByRole('combobox', { name: 'Category' }).click();
    await page.getByRole('option', { name: 'Roller Coaster', exact: true }).click();
    await form.getByRole('combobox', { name: 'Area' }).click();
    await page.getByRole('option', { name: 'Forbidden Valley', exact: true }).click();
    await form.getByLabel('Minimum height (cm)').fill('140');
    await form.getByLabel('Maximum height (cm)').fill('195');
    await form.getByLabel('Height (m)', { exact: true }).fill('60');
    await form.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Operating', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();

    // Ride sheet shows every field.
    await expect(heading(page)).toHaveText(rideName);
    await expect(section(page, 'Details')).toContainText(parkName);
    await expect(section(page, 'Details')).toContainText('Roller Coaster');
    await expect(section(page, 'Details')).toContainText('Forbidden Valley');
    await expect(section(page, 'Details')).toContainText('140 cm');
    await expect(section(page, 'Details')).toContainText('195 cm');
    await expect(section(page, 'Details')).toContainText('60 m');
    await expectAccessible(page);

    // Edit the Ride's details (Area + heights) and name.
    await section(page, 'Details').getByRole('button', { name: 'Edit details' }).click();
    const detailsForm = section(page, 'Details').getByRole('form', { name: 'Edit Ride details' });
    await detailsForm.getByRole('combobox', { name: 'Area' }).click();
    await page.getByRole('option', { name: 'X-Sector', exact: true }).click();
    await detailsForm.getByLabel('Minimum height (cm)').fill('135');
    await detailsForm.getByLabel('Maximum height (cm)').fill('');
    await detailsForm.getByLabel('Height (m)', { exact: true }).fill('61.3');
    await detailsForm.getByLabel('Launched').selectOption('false');
    await expectAccessible(page);
    await detailsForm.getByRole('button', { name: 'Save' }).click();
    await expect(detailsForm).toBeHidden();
    await expect(section(page, 'Details')).toContainText('X-Sector');
    await expect(section(page, 'Details')).toContainText('135 cm');
    await expect(section(page, 'Details')).toContainText('61.3 m');
    await expect(section(page, 'Details').getByText('No', { exact: true })).toBeVisible();

    const renamed = `${rideName} Reborn`;
    await sheet(page).getByRole('button', { name: 'Edit name', exact: true }).click();
    await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
    const renameForm = sheet(page).getByRole('form', { name: 'Rename' });
    await renameForm.getByLabel('New name').fill(renamed);
    await renameForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(renamed);
    await expectAccessible(page);

    // Park sheet groups the Ride under its Area.
    await page.goto(parkUrl);
    const ridesSection = section(page, 'In this Park').locator('section', {
        has: page.getByRole('heading', { name: 'Rides', level: 3 }),
    });
    await expect(ridesSection).toContainText('X-Sector');
    await expect(ridesSection.getByRole('link', { name: renamed, exact: true })).toBeVisible();
    await expectAccessible(page);
});

test('a Retheme stays on the same Ride and a Relocation links both Ride sheets', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const original = `Timber Run ${suffix}`;
    const rethemed = `${original} Reborn`;
    const relocated = `Ridge Racer ${suffix}`;
    await createParkWithAreas(page, `Cedar Valley ${suffix}`, []);
    await addFromPark(page, 'Ride');
    const newRide = sheet(page).getByRole('form', { name: 'New Ride' });
    await newRide.getByLabel('Name', { exact: true }).fill(original);
    await newRide.getByRole('combobox', { name: 'Category' }).click();
    await page.getByRole('option', { name: 'Flat Ride', exact: true }).click();
    await newRide.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(original);
    const oldRideUrl = page.url();

    const history = section(page, 'Name History');
    await history.getByRole('button', { name: 'Edit Name History' }).click();
    const historyForm = history.getByRole('form', { name: 'Edit the Name History' });
    await historyForm.getByRole('button', { name: 'Add an entry' }).click();
    await historyForm.getByRole('textbox', { name: 'Name', exact: true }).last().fill(rethemed);
    await expectAccessible(page);
    await historyForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(rethemed);
    await expect(page).toHaveURL(oldRideUrl);
    await expect(history.getByText(original, { exact: true })).toBeVisible();
    await expect(history.getByText(rethemed, { exact: true })).toBeVisible();

    await createParkWithAreas(page, `Silver Ridge ${suffix}`, []);
    await addFromPark(page, 'Ride');
    await newRide.getByLabel('Name', { exact: true }).fill(relocated);
    await newRide.getByRole('combobox', { name: 'Category' }).click();
    await page.getByRole('option', { name: 'Flat Ride', exact: true }).click();
    await newRide.getByLabel('Relocated from').fill(oldRideUrl);
    await expectAccessible(page);
    await newRide.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(relocated);
    await expectAccessible(page);
    const details = section(page, 'Details');
    await expect(details.getByText('Relocated from', { exact: true })).toBeVisible();
    await details.getByRole('link', { name: rethemed, exact: true }).click();
    await expect(heading(page)).toHaveText(rethemed);
    await expect(details.getByText('Relocated to', { exact: true })).toBeVisible();
    await expectAccessible(page);
    await details.getByRole('link', { name: relocated, exact: true }).click();
    await expect(heading(page)).toHaveText(relocated);
});

test('Review shows why a Pending Relocation cannot be Accepted', async ({ page, browser, baseURL }) => {
    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    const suffix = crypto.randomUUID().slice(0, 8);
    const pendingName = `Pending Relocation ${suffix}`;

    async function newRide(editor: Page, park: string, name: string, source?: string) {
        await editor.goto(park);
        await addFromPark(editor, 'Ride');
        const form = sheet(editor).getByRole('form', { name: 'New Ride' });
        await form.getByLabel('Name', { exact: true }).fill(name);
        await form.getByRole('combobox', { name: 'Category' }).click();
        await editor.getByRole('option', { name: 'Flat Ride', exact: true }).click();
        if (source) await form.getByLabel('Relocated from').fill(source);
        await form.getByRole('button', { name: 'Save' }).click();
    }

    try {
        await signInContributor(page, 'moderator');
        const oldPark = await createParkWithAreas(page, `Old Park ${suffix}`, []);
        const newPark = await createParkWithAreas(page, `New Park ${suffix}`, []);
        const sourceName = `Original Ride ${suffix}`;
        await newRide(page, oldPark, sourceName);
        await expect(heading(page)).toHaveText(sourceName);
        const source = page.url();

        await signInContributor(author);
        await newRide(author, newPark, pendingName, source);
        await expect(author).toHaveURL('/settings?created=ride#your-revisions');
        const acceptedName = `Accepted Relocation ${suffix}`;
        await newRide(page, newPark, acceptedName, source);
        await expect(heading(page)).toHaveText(acceptedName);

        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name: pendingName, exact: true });
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card.getByRole('alert')).toHaveText(/has not already relocated/);
    } finally {
        await context.close();
    }
});

test('a Flat Ride has no Coaster stats on its form or sheet', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    await createParkWithAreas(page, `Flat Ride Park ${crypto.randomUUID().slice(0, 8)}`, []);
    await addFromPark(page, 'Ride');
    const form = sheet(page).getByRole('form', { name: 'New Ride' });
    await form.getByLabel('Name', { exact: true }).fill('Carousel');
    await form.getByRole('combobox', { name: 'Category' }).click();
    await page.getByRole('option', { name: 'Flat Ride', exact: true }).click();
    await expect(form.getByLabel('Height (m)', { exact: true })).toHaveCount(0);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText('Carousel');
    const details = section(page, 'Details');
    await expect(details.getByText('Launched', { exact: true })).toHaveCount(0);
    await details.getByRole('button', { name: 'Edit details' }).click();
    await expect(details.getByRole('form', { name: 'Edit Ride details' })).toBeVisible();
    await expect(details.getByRole('group', { name: 'Coaster stats' })).toHaveCount(0);
    await expectAccessible(page);
});

test('a Ride names a Manufacturer and appears on its sheet', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const manufacturerName = `Foundry ${suffix}`;
    const rideName = `Coaster ${suffix}`;
    await page.goto('/manufacturers/new');
    const manufacturerForm = sheet(page).getByRole('form', { name: 'New Manufacturer' });
    await manufacturerForm.getByLabel('Name', { exact: true }).fill(manufacturerName);
    await manufacturerForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(manufacturerName);
    await expect(section(page, 'Rides')).toContainText('No Rides yet.');

    await createParkWithAreas(page, `Park ${suffix}`, []);
    await addFromPark(page, 'Ride');
    const rideForm = sheet(page).getByRole('form', { name: 'New Ride' });
    await rideForm.getByLabel('Name', { exact: true }).fill(rideName);
    await rideForm.getByRole('combobox', { name: 'Category' }).click();
    await page.getByRole('option', { name: 'Roller Coaster', exact: true }).click();
    await rideForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(rideName);
    await expect(section(page, 'Details').getByRole('link', { name: manufacturerName })).toHaveCount(0);

    await section(page, 'Details').getByRole('button', { name: 'Edit details' }).click();
    const details = section(page, 'Details').getByRole('form', { name: 'Edit Ride details' });
    const manufacturer = details.getByRole('combobox', { name: 'Manufacturer' });
    await expect(manufacturer).toBeFocused();
    await manufacturer.click();
    await page.getByRole('option', { name: manufacturerName, exact: true }).click();
    await expectAccessible(page);
    await details.getByRole('button', { name: 'Save' }).click();
    const manufacturerLink = section(page, 'Details').getByRole('link', { name: manufacturerName, exact: true });
    await expect(manufacturerLink).toBeVisible();
    await expectShell(page);
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expectAccessible(page);

    await manufacturerLink.click();
    await expect(heading(page)).toHaveText(manufacturerName);
    await expectShell(page);
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'light' });
    await expectAccessible(page);
    await section(page, 'Rides').getByRole('link', { name: rideName, exact: true }).click();
    await expect(heading(page)).toHaveText(rideName);
});

test('a Pending Ride appears in Your Revisions and can be accepted from Review', async ({ page, browser, baseURL }) => {
    await signInContributor(page, 'moderator');
    const parkName = `Review Park ${crypto.randomUUID().slice(0, 8)}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Main Street']);

    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    try {
        await signInContributor(author);
        await author.goto(parkUrl);
        await addFromPark(author, 'Ride');
        const form = sheet(author).getByRole('form', { name: 'New Ride' });
        const rideName = `Pending Coaster ${crypto.randomUUID().slice(0, 8)}`;
        await form.getByLabel('Name', { exact: true }).fill(rideName);
        await form.getByRole('combobox', { name: 'Category' }).click();
        await author.getByRole('option', { name: 'Roller Coaster', exact: true }).click();
        await form.getByRole('combobox', { name: 'Area' }).click();
        await author.getByRole('option', { name: 'Main Street', exact: true }).click();
        await expectAccessible(author);
        await form.getByRole('button', { name: 'Save' }).click();

        await expect(author).toHaveURL('/settings?created=ride#your-revisions');
        await expect(sheet(author).getByText('Your new Ride is awaiting review.', { exact: false })).toBeVisible();
        const ownRevision = sheet(author)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: rideName });
        await expect(ownRevision).toContainText('Ride');
        await expect(ownRevision).toContainText('Awaiting review');
        await expectAccessible(author);

        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name: rideName, exact: true });
        await expect(card).toContainText('New Ride');
        await expect(card).toContainText('Roller Coaster');
        await expectAccessible(page);
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card).toHaveCount(0);

        await sheet(page).getByRole('tab', { name: 'Recent' }).click();
        const rideLink = card.getByRole('link', { name: rideName, exact: true });
        await expect(rideLink).toBeVisible();
        await expectAccessible(page);
        const rideUrl = await rideLink.getAttribute('href');
        if (!rideUrl) throw new Error('Missing Ride URL');
        await author.goto(rideUrl);
        await expect(heading(author)).toHaveText(rideName);
        await expectAccessible(author);

        const details = section(author, 'Details');
        await details.getByRole('button', { name: 'Edit details' }).click();
        const edit = details.getByRole('form', { name: 'Edit Ride details' });
        await edit.getByLabel('Minimum height (cm)').fill('140');
        await edit.getByRole('button', { name: 'Save' }).click();
        await expect(edit).toHaveCount(0);

        await page.goto('/review');
        const reason = 'The minimum height could not be verified.';
        await card.getByRole('button', { name: 'Reject', exact: true }).click();
        await card.getByRole('textbox', { name: 'Reason' }).fill(reason);
        await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
        await expect(card).toHaveCount(0);

        const guestContext = await browser.newContext({ baseURL });
        try {
            const guest = await guestContext.newPage();
            await guest.goto(rideUrl);
            await expect(heading(guest)).toHaveText(rideName);
            const rejected = section(guest, 'Revisions').getByRole('listitem').filter({ hasText: reason });
            await expect(rejected.getByText('rejected', { exact: true })).toBeVisible();
            await expect(rejected.getByText(reason, { exact: true })).toBeVisible();
            await expectShell(guest);
            await guest.emulateMedia({ colorScheme: 'light' });
            await expectAccessible(guest);
            await guest.emulateMedia({ colorScheme: 'dark' });
            await expectAccessible(guest);
        } finally {
            await guestContext.close();
        }
    } finally {
        await context.close();
    }
});
