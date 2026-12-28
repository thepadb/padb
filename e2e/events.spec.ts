import type { Page } from '@playwright/test';
import { parkUrl } from '@/lib/park';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible } from './expectations';
import { heading, section, sheet } from './park-sheet';
import { addPark } from './seed';

async function newEvent(page: Page, park: { id: string; name: string }) {
    await page.goto(parkUrl(park));
    await section(page, 'Events').getByRole('link', { name: 'Add Event' }).click();
    await expect(heading(page)).toHaveText(`New Event at ${park.name}`);
    return sheet(page).getByRole('form', { name: 'New Event' });
}

test('a Trusted Contributor adds an Event, edits its Season and finds it in the browse tree', async ({ page }) => {
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const park = await addPark({ name: `Festival Park ${suffix}`, country: 'GB' });
    const name = `Fright Nights ${suffix}`;
    const form = await newEvent(page, park);
    await expectAccessible(page);
    await form.getByLabel('Name', { exact: true }).fill(name);
    await form.getByRole('combobox', { name: 'Season' }).selectOption('halloween');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(name);
    await expect(section(page, 'Name History')).toContainText(name);
    const details = section(page, 'Details');
    await expect(details).toContainText('Halloween');
    await details.getByRole('button', { name: 'Edit Season' }).click();
    const edit = details.getByRole('form', { name: 'Change the Season' });
    await edit.getByRole('combobox', { name: 'New Season' }).selectOption('autumn');
    await expectAccessible(page);
    await edit.getByRole('button', { name: 'Save' }).click();
    await expect(edit).toBeHidden();
    await expect(details).toContainText('Autumn');
    await expectAccessible(page);

    await page.goto(parkUrl(park));
    await expect(section(page, 'Events').getByRole('link', { name, exact: true })).toBeVisible();
    const tree = page.getByRole('navigation', { name: 'Browse' });
    await tree.getByRole('button', { name: `Contents of ${park.name}` }).click();
    await tree.getByRole('button', { name: `Events at ${park.name}` }).click();
    await tree.getByRole('link', { name, exact: true }).click();
    await expect(heading(page)).toHaveText(name);
    await expectAccessible(page);
});

test('a Pending Event appears in Your Revisions and can be Accepted from the queue', async ({
    page,
    browser,
    baseURL,
}) => {
    const context = await browser.newContext({ baseURL });
    const author = await context.newPage();
    try {
        await signInContributor(author);
        const suffix = crypto.randomUUID().slice(0, 8);
        const park = await addPark({ name: `Review Park ${suffix}`, country: 'GB' });
        const name = `Winter Lights ${suffix}`;
        const form = await newEvent(author, park);
        await form.getByLabel('Name', { exact: true }).fill(name);
        await form.getByRole('combobox', { name: 'Season' }).selectOption('winter');
        await form.getByRole('button', { name: 'Save' }).click();
        await expect(author).toHaveURL('/settings?created=event#your-revisions');
        const ownRevision = sheet(author)
            .getByRole('list', { name: 'Your Revisions' })
            .getByRole('listitem')
            .filter({ hasText: name });
        await expect(ownRevision).toContainText('Awaiting review');
        await expectAccessible(author);

        await signInContributor(page, 'moderator');
        await page.goto('/review');
        const card = sheet(page).getByRole('listitem', { name, exact: true });
        await expect(card).toContainText('New Event');
        await expect(card).toContainText('Winter');
        await expectAccessible(page);
        await card.getByRole('button', { name: 'Accept', exact: true }).click();
        await expect(card).toHaveCount(0);
        await sheet(page).getByRole('tab', { name: 'Recent' }).click();
        await card.getByRole('link', { name, exact: true }).click();
        await expect(heading(page)).toHaveText(name);
        await expectAccessible(page);
    } finally {
        await context.close();
    }
});
