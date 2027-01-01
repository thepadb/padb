import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible } from './expectations';
import { heading, section, sheet } from './park-sheet';
import { parkParam } from '@/lib/park';
import { addPark } from './seed';

async function newOperator(page: Page) {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Operators' }).click();
    await expect(heading(page)).toHaveText('Operators');
    await expectAccessible(page);
    await sheet(page).getByRole('link', { name: 'New Operator' }).click();
    await expect(heading(page)).toHaveText('New Operator');
    return sheet(page).getByRole('form', { name: 'New Operator' });
}

test('a Trusted Contributor creates, edits and views an Operator', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const form = await newOperator(page);
    await expectAccessible(page);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByText('Enter the Operator’s name.')).toBeVisible();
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
    await browse.getByRole('link', { name: 'Operators' }).click();
    await expect(browse).toBeHidden();
    await sheet(page).getByRole('link', { name: lastName, exact: true }).click();
    await expect(heading(page)).toHaveText(lastName);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    await expectAccessible(page);
});

test('a Pending Operator appears in Your Revisions and can be accepted and removed', async ({
    page,
    browser,
    baseURL,
}) => {
    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    try {
        await signInContributor(author);
        const form = await newOperator(author);
        const name = `Reviewed Foundry ${crypto.randomUUID().slice(0, 8)}`;
        await form.getByLabel('Name', { exact: true }).fill(name);
        await expectAccessible(author);
        await form.getByRole('button', { name: 'Save' }).click();
        await expect(author).toHaveURL('/settings?created=operator#your-revisions');
        await expect(sheet(author).getByText('Your new Operator is awaiting review.', { exact: false })).toBeVisible();
        const ownRevision = sheet(author)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: name });
        await expect(ownRevision).toContainText('Operator');
        await expect(ownRevision).toContainText('Awaiting review');
        await expectAccessible(author);

        await signInContributor(page, 'moderator');
        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name, exact: true });
        await expect(card).toContainText('New Operator');
        await expectAccessible(page);
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card).toHaveCount(0);
        await sheet(page).getByRole('tab', { name: 'Recent' }).click();
        const operator = card.getByRole('link', { name, exact: true });
        await expect(operator).toBeVisible();
        await expectAccessible(page);
        const url = await operator.getAttribute('href');
        if (!url) throw new Error('Missing Operator URL');
        await author.goto(url);
        await expect(heading(author)).toHaveText(name);
        await expectAccessible(author);

        await card.getByRole('button', { name: 'Reject' }).click();
        await card.getByRole('textbox', { name: 'Reason' }).fill('Duplicate Operator');
        await expectAccessible(page);
        await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
        await expect(card.getByText('Rejected. Reason: Duplicate Operator')).toBeVisible();
        await sheet(page).getByRole('tab', { name: 'Rejected' }).click();
        await expect(card).toContainText('New Operator');
        await expectAccessible(page);
        const removed = await page.goto(url);
        expect(removed?.status()).toBe(410);
        await expect(heading(page)).toHaveText('Operator removed');
        await expectAccessible(page);
    } finally {
        await context.close();
    }
});

test('an Operator added to a Park’s Operator History lists that Park on its sheet', async ({ page }) => {
    const suffix = crypto.randomUUID().slice(0, 8);
    const park = await addPark({ name: `Operated Gardens ${suffix}`, country: 'GB-ENG' });
    await signInContributor(page, 'trusted_contributor');
    const name = `Leisure ${suffix}`;
    const form = await newOperator(page);
    await form.getByLabel('Name', { exact: true }).fill(name);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(name);
    await expect(section(page, 'Parks')).toContainText('No Parks yet.');

    await page.goto(`/parks/${parkParam(park)}`);
    const history = section(page, 'Operator History');
    await expect(history).toContainText('No Operator History yet.');
    await history.getByRole('button', { name: 'Edit Operator History' }).click();
    const edit = history.getByRole('form', { name: 'Edit the Operator History' });
    await edit.getByRole('button', { name: 'Add an entry' }).click();
    await edit.getByRole('button', { name: 'Save' }).click();
    await expect(edit.getByText('Choose an Operator.').first()).toBeVisible();
    await expectAccessible(page);
    await edit.getByRole('combobox', { name: 'Operator' }).click();
    await page.getByRole('option', { name, exact: true }).click();
    await expectAccessible(page);
    await edit.getByRole('button', { name: 'Save' }).click();
    await expect(edit).toBeHidden();
    await expect(history.getByRole('link', { name, exact: true })).toBeVisible();
    await expectAccessible(page);

    await history.getByRole('link', { name, exact: true }).click();
    await expect(heading(page)).toHaveText(name);
    const parks = section(page, 'Parks');
    await expect(parks.getByRole('link', { name: park.name, exact: true })).toBeVisible();
    await expect(parks).toContainText('Present');
    await expectAccessible(page);
});
