import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible } from './expectations';
import { heading, section, sheet } from './park-sheet';

async function newManufacturer(page: Page) {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Manufacturers' }).click();
    await expect(heading(page)).toHaveText('Manufacturers');
    await expectAccessible(page);
    await sheet(page).getByRole('link', { name: 'New Manufacturer' }).click();
    await expect(heading(page)).toHaveText('New Manufacturer');
    return sheet(page).getByRole('form', { name: 'New Manufacturer' });
}

test('a Trusted Contributor creates, edits and views a Manufacturer', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const form = await newManufacturer(page);
    await expectAccessible(page);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByText('Enter the Manufacturer’s name.')).toBeVisible();
    await expectAccessible(page);

    const name = `Foundry ${crypto.randomUUID().slice(0, 8)}`;
    const renamed = `${name} Works`;
    await form.getByLabel('Name', { exact: true }).fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('France');
    await page.getByRole('option', { name: 'France', exact: true }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(name);
    await expect(section(page, 'Details')).toContainText('France');
    await expectAccessible(page);

    await sheet(page).getByRole('button', { name: 'Edit name', exact: true }).click();
    await expectAccessible(page);
    await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
    const rename = sheet(page).getByRole('form', { name: 'Rename' });
    await rename.getByLabel('New name').fill(renamed);
    await expectAccessible(page);
    await rename.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(renamed);

    const history = section(page, 'Name History');
    await history.getByRole('button', { name: 'Edit Name History' }).click();
    const editHistory = history.getByRole('form', { name: 'Edit the Name History' });
    await editHistory.getByRole('button', { name: 'Add an entry' }).click();
    const lastName = `${name} Engineering`;
    await editHistory.getByRole('textbox', { name: 'Name', exact: true }).last().fill(lastName);
    await expectAccessible(page);
    await editHistory.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(lastName);
    await expect(history.getByRole('cell', { name: name, exact: true })).toBeVisible();

    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const country = sheet(page).getByRole('form', { name: 'Change the country' });
    await expectAccessible(page);
    await country.getByRole('button', { name: 'Clear selection' }).click();
    await country.getByRole('button', { name: 'Save' }).click();
    await expect(country).toBeHidden();
    await expect(section(page, 'Details')).toContainText('Unknown');
    await expectAccessible(page);

    await page.setViewportSize({ width: 320, height: 720 });
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Browse' }).click();
    const browse = page.getByRole('dialog', { name: 'Browse' });
    await expectAccessible(page);
    await browse.getByRole('link', { name: 'Manufacturers' }).click();
    await expect(browse).toBeHidden();
    await sheet(page).getByRole('link', { name: lastName, exact: true }).click();
    await expect(heading(page)).toHaveText(lastName);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await expectAccessible(page);
});

test('a Pending Manufacturer appears in Your Revisions and can be accepted and removed', async ({
    page,
    browser,
    baseURL,
}) => {
    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    try {
        await signInContributor(author);
        const form = await newManufacturer(author);
        const name = `Reviewed Foundry ${crypto.randomUUID().slice(0, 8)}`;
        await form.getByLabel('Name', { exact: true }).fill(name);
        await expectAccessible(author);
        await form.getByRole('button', { name: 'Save' }).click();
        await expect(author).toHaveURL('/settings?created=manufacturer#your-revisions');
        await expect(
            sheet(author).getByText('Your new Manufacturer is awaiting review.', { exact: false }),
        ).toBeVisible();
        const ownRevision = sheet(author)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: name });
        await expect(ownRevision).toContainText('Manufacturer');
        await expect(ownRevision).toContainText('Awaiting review');
        await expectAccessible(author);

        await signInContributor(page, 'moderator');
        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name, exact: true });
        await expect(card).toContainText('New Manufacturer');
        await expectAccessible(page);
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card).toHaveCount(0);
        await sheet(page).getByRole('tab', { name: 'Recent' }).click();
        const manufacturer = card.getByRole('link', { name, exact: true });
        await expect(manufacturer).toBeVisible();
        await expectAccessible(page);
        const url = await manufacturer.getAttribute('href');
        if (!url) throw new Error('Missing Manufacturer URL');
        await author.goto(url);
        await expect(heading(author)).toHaveText(name);
        await expectAccessible(author);

        await card.getByRole('button', { name: 'Reject' }).click();
        await card.getByRole('textbox', { name: 'Reason' }).fill('Duplicate Manufacturer');
        await expectAccessible(page);
        await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
        await expect(card.getByText('Rejected. Reason: Duplicate Manufacturer')).toBeVisible();
        await sheet(page).getByRole('tab', { name: 'Rejected' }).click();
        await expect(card).toContainText('New Manufacturer');
        await expectAccessible(page);
        const removed = await page.goto(url);
        expect(removed?.status()).toBe(410);
        await expect(heading(page)).toHaveText('Manufacturer removed');
        await expectAccessible(page);
    } finally {
        await context.close();
    }
});
