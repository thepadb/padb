import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell } from './expectations';
import { heading, section, sheet } from './park-sheet';

async function addFromPark(
    page: Page,
    kind: 'Ride' | 'Show' | 'Meet & Greet' | 'Walk-through' | 'Restaurant' | 'Shop',
) {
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

test('a Trusted Contributor creates a Show from a Park sheet, edits it, and finds it in the browse tree', async ({
    page,
}) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const parkName = `Show Park ${suffix}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Theatre District', 'Lakeside']);
    await expectAccessible(page);

    // Add a Show from the Park sheet's shared Add menu.
    await addFromPark(page, 'Show');
    await expect(heading(page)).toHaveText('New Show');
    await expectShell(page);
    await expectAccessible(page);

    const showName = `Magic Revue ${suffix}`;
    const form = sheet(page).getByRole('form', { name: 'New Show' });
    await form.getByLabel('Name', { exact: true }).fill(showName);
    await form.getByRole('combobox', { name: 'Area' }).click();
    await page.getByRole('option', { name: 'Theatre District', exact: true }).click();
    await form.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Operating', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();

    // Show sheet shows Park, Area, Status, Name History, and Status History.
    await expect(heading(page)).toHaveText(showName);
    await expect(section(page, 'Details')).toContainText(parkName);
    await expect(section(page, 'Details')).toContainText('Theatre District');
    await expect(section(page, 'Name History')).toContainText(showName);
    await expect(section(page, 'Status History')).toContainText('Operating');
    await expectShell(page);
    await expectAccessible(page);

    // Edit the Show's Area and rename it.
    await section(page, 'Details').getByRole('button', { name: 'Edit details' }).click();
    const detailsForm = section(page, 'Details').getByRole('form', { name: 'Edit Show details' });
    await detailsForm.getByRole('combobox', { name: 'Area' }).click();
    await page.getByRole('option', { name: 'Lakeside', exact: true }).click();
    await expectAccessible(page);
    await detailsForm.getByRole('button', { name: 'Save' }).click();
    await expect(detailsForm).toBeHidden();
    await expect(section(page, 'Details')).toContainText('Lakeside');

    const renamed = `${showName} Encore`;
    await sheet(page).getByRole('button', { name: 'Edit name', exact: true }).click();
    await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
    const renameForm = sheet(page).getByRole('form', { name: 'Rename' });
    await renameForm.getByLabel('New name').fill(renamed);
    await renameForm.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(renamed);
    await expect(section(page, 'Name History')).toContainText(showName);
    await expect(section(page, 'Name History')).toContainText(renamed);
    await expectAccessible(page);

    // Park sheet groups the Show under Shows -> Area and omits Rides since there are none.
    await page.goto(parkUrl);
    const showsSection = section(page, 'In this Park').locator('section', {
        has: page.getByRole('heading', { name: 'Shows', level: 3 }),
    });
    await expect(showsSection).toContainText('Lakeside');
    await expect(showsSection.getByRole('link', { name: renamed, exact: true })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Rides', level: 3 })).toHaveCount(0);
    await expectAccessible(page);

    // Browse tree lists the Show under the Park.
    const tree = page.getByRole('navigation', { name: 'Browse' });
    await tree.getByRole('button', { name: `Contents of ${parkName}` }).click();
    const branch = tree.getByRole('button', { name: `Shows at ${parkName}` });
    await branch.click();
    const showLink = tree.getByRole('link', { name: renamed, exact: true });
    await expect(showLink).toBeVisible();
    await showLink.click();
    await expect(heading(page)).toHaveText(renamed);
});

test('a Pending Show appears in Your Revisions and can be accepted from Review', async ({ page, browser, baseURL }) => {
    await signInContributor(page, 'moderator');
    const suffix = crypto.randomUUID().slice(0, 8);
    const parkName = `Review Show Park ${suffix}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Main Square']);

    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    try {
        await signInContributor(author);
        await author.goto(parkUrl);
        await addFromPark(author, 'Show');
        const form = sheet(author).getByRole('form', { name: 'New Show' });
        const showName = `Pending Parade ${suffix}`;
        await form.getByLabel('Name', { exact: true }).fill(showName);
        await form.getByRole('combobox', { name: 'Area' }).click();
        await author.getByRole('option', { name: 'Main Square', exact: true }).click();
        await expectAccessible(author);
        await form.getByRole('button', { name: 'Save' }).click();

        await expect(author).toHaveURL('/settings?created=show#your-revisions');
        await expect(sheet(author).getByText('Your new Show is awaiting review.', { exact: false })).toBeVisible();
        const ownRevision = sheet(author)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: showName });
        await expect(ownRevision).toContainText('Show');
        await expect(ownRevision).toContainText('Awaiting review');
        await expectAccessible(author);

        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name: showName, exact: true });
        await expect(card).toContainText('New Show');
        await expectAccessible(page);
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card).toHaveCount(0);

        await page.goto(parkUrl);
        const showsSection = section(page, 'In this Park').locator('section', {
            has: page.getByRole('heading', { name: 'Shows', level: 3 }),
        });
        await expect(showsSection.getByRole('link', { name: showName, exact: true })).toBeVisible();
    } finally {
        await context.close();
    }
});

test('Meet & Greets and Walk-throughs can be added from a Park and found in Browse', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const parkName = `Attraction Park ${suffix}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Main Square']);
    const kinds = [
        { singular: 'Meet & Greet', plural: 'Meet & Greets', name: `Meet the Mascot ${suffix}` },
        { singular: 'Walk-through', plural: 'Walk-throughs', name: `Fairy Garden ${suffix}` },
    ] as const;

    await kinds.reduce(async (previous, kind) => {
        await previous;
        await page.goto(parkUrl);
        await addFromPark(page, kind.singular);
        const form = sheet(page).getByRole('form', { name: `New ${kind.singular}` });
        await form.getByLabel('Name', { exact: true }).fill(kind.name);
        await form.getByRole('combobox', { name: 'Area' }).click();
        await page.getByRole('option', { name: 'Main Square', exact: true }).click();
        await expectAccessible(page);
        await form.getByRole('button', { name: 'Save' }).click();

        await expect(heading(page)).toHaveText(kind.name);
        await expect(section(page, 'Name History')).toContainText(kind.name);
        await expect(section(page, 'Status History')).toBeVisible();
        await expectAccessible(page);
    }, Promise.resolve());

    await page.goto(parkUrl);
    const attractions = section(page, 'In this Park');
    await expect(attractions.getByRole('heading', { level: 3 })).toHaveText(kinds.map(kind => kind.plural));
    await Promise.all(kinds.map(kind => expect(attractions.getByRole('link', { name: kind.name })).toBeVisible()));
    const tree = page.getByRole('navigation', { name: 'Browse' });
    await tree.getByRole('button', { name: `Contents of ${parkName}` }).click();
    await kinds.reduce(async (previous, kind) => {
        await previous;
        await tree.getByRole('button', { name: `${kind.plural} at ${parkName}` }).click();
        await expect(tree.getByRole('link', { name: kind.name })).toBeVisible();
    }, Promise.resolve());
    await expectAccessible(page);
    await tree.getByRole('link', { name: kinds[1].name }).click();
    await expect(heading(page)).toHaveText(kinds[1].name);
    await expect(tree.getByRole('button', { name: `${kinds[0].plural} at ${parkName}` })).toBeVisible();
});

test('Restaurants and Shops can be added from a Park and found in Browse', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const parkName = `Dining and Shopping Park ${suffix}`;
    const parkUrl = await createParkWithAreas(page, parkName, ['Main Square']);
    const kinds = [
        { singular: 'Restaurant', plural: 'Restaurants', name: `Carousel Café ${suffix}` },
        { singular: 'Shop', plural: 'Shops', name: `Carousel Gifts ${suffix}` },
    ] as const;

    await expect(section(page, 'Restaurants and Shops')).toContainText('No Restaurants or Shops yet.');
    await kinds.reduce(async (previous, kind) => {
        await previous;
        await addFromPark(page, kind.singular);
        const form = sheet(page).getByRole('form', { name: `New ${kind.singular}` });
        await form.getByLabel('Name', { exact: true }).fill(kind.name);
        await form.getByRole('combobox', { name: 'Area' }).click();
        await page.getByRole('option', { name: 'Main Square', exact: true }).click();
        await expectAccessible(page);
        await form.getByRole('button', { name: 'Save' }).click();
        await expect(heading(page)).toHaveText(kind.name);
        await expect(section(page, 'Name History')).toContainText(kind.name);
        await expect(section(page, 'Status History')).toBeVisible();
        await expectAccessible(page);
        await page.goto(parkUrl);
    }, Promise.resolve());

    const attractions = section(page, 'In this Park');
    const diningAndShopping = section(page, 'Restaurants and Shops');
    await expect(attractions).toContainText('Nothing added yet.');
    await expect(diningAndShopping.getByRole('heading', { level: 3 })).toHaveText(kinds.map(kind => kind.plural));
    await expect(diningAndShopping.getByRole('heading', { level: 4 })).toHaveText(['Main Square', 'Main Square']);

    const tree = page.getByRole('navigation', { name: 'Browse' });
    await tree.getByRole('button', { name: `Contents of ${parkName}` }).click();
    await kinds.reduce(async (previous, kind) => {
        await previous;
        const link = diningAndShopping.getByRole('link', { name: kind.name });
        await expect(link).toBeVisible();
        await tree.getByRole('button', { name: `${kind.plural} at ${parkName}` }).click();
        const treeLink = tree.getByRole('link', { name: kind.name });
        await expect(treeLink).toBeVisible();
        expect(await treeLink.getAttribute('href')).toBe(await link.getAttribute('href'));
    }, Promise.resolve());
    await expectAccessible(page);
});
