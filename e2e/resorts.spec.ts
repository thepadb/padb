import type { Page } from '@playwright/test';
import { parkUrl } from '@/lib/park';
import { setUniqueClientIp } from './account';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell } from './expectations';
import { heading, section, sheet } from './park-sheet';
import { addPark, moderate } from './seed';

async function newResort(page: Page) {
    await page.goto('/resorts/new');
    return sheet(page).getByRole('form', { name: 'New Resort' });
}

async function createResort(page: Page, name: string) {
    const form = await newResort(page);
    await form.getByRole('textbox', { name: 'Name', exact: true }).fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('Norway');
    await page.getByRole('option', { name: 'Norway', exact: true }).click();
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(heading(page)).toHaveText(name);
    return new URL(page.url()).pathname;
}

async function changeParkResort(page: Page, option: string) {
    const details = section(page, 'Details');
    await details.getByRole('button', { name: 'Edit Resort' }).click();
    const form = details.getByRole('form', { name: 'Change the Resort' });
    const resort = form.getByRole('combobox', { name: 'Resort' });
    await expect(resort).toBeFocused();
    await resort.selectOption({ label: option });
    await expectAccessible(page);
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(form).toBeHidden();
}

test('a Contributor creates a Resort and edits its name in place', async ({ page }) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'trusted_contributor');
    const form = await newResort(page);
    await expect(heading(page)).toHaveText('New Resort');
    await expectShell(page);
    await expectAccessible(page);
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(form.getByRole('textbox', { name: 'Name', exact: true })).toHaveAccessibleDescription(
        /Enter the Resort’s name/,
    );
    await expect(form.getByRole('combobox', { name: 'Country' })).toHaveAccessibleDescription(
        /Choose the Resort’s country/,
    );
    await expectAccessible(page);

    const suffix = crypto.randomUUID().slice(0, 8);
    const name = `Created Resort ${suffix}`;
    await form.getByRole('textbox', { name: 'Name', exact: true }).fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('Norway');
    await page.getByRole('option', { name: 'Norway', exact: true }).click();
    await form.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Operating', exact: true }).click();
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page).toHaveURL(new RegExp(`/resorts/[0-9a-f-]{36}-created-resort-${suffix}$`));
    await expect(heading(page)).toHaveText(name);
    await expect(section(page, 'Status History').getByRole('cell', { name: 'Operating' })).toBeVisible();
    await expect(section(page, 'Parks').getByText('No Parks yet.')).toBeVisible();

    await sheet(page).getByRole('button', { name: 'Edit name', exact: true }).click();
    await sheet(page).getByRole('button', { name: 'It was renamed' }).click();
    const rename = sheet(page).getByRole('form', { name: 'Rename' });
    const renamed = `Renamed Resort ${suffix}`;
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

test('a Trusted Contributor edits a Resort’s Operator History and visitors can read it', async ({
    page,
    browser,
    baseURL,
}) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'trusted_contributor');
    const suffix = crypto.randomUUID().slice(0, 8);
    const operator = `Leisure ${suffix}`;
    await page.goto('/operators/new');
    const createOperator = sheet(page).getByRole('form', { name: 'New Operator' });
    await createOperator.getByLabel('Name', { exact: true }).fill(operator);
    await createOperator.getByRole('button', { name: 'Save' }).click();
    await expect(heading(page)).toHaveText(operator);
    const operatorPath = new URL(page.url()).pathname;

    const resortPath = await createResort(page, `Operated Resort ${suffix}`);
    const history = section(page, 'Operator History');
    await expect(history).toContainText('No Operator History yet.');
    await history.getByRole('button', { name: 'Edit Operator History' }).click();
    const edit = history.getByRole('form', { name: 'Edit the Operator History' });
    await edit.getByRole('button', { name: 'Add an entry' }).click();
    await edit.getByRole('button', { name: 'Save' }).click();
    await expect(edit.getByText('Choose an Operator.').first()).toBeVisible();
    await expectAccessible(page);
    await edit.getByRole('combobox', { name: 'Operator' }).click();
    await page.getByRole('option', { name: operator, exact: true }).click();
    await edit.getByRole('button', { name: 'Save' }).click();
    await expect(edit).toBeHidden();
    await expect(history.getByRole('link', { name: operator, exact: true })).toBeVisible();
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expectAccessible(page);

    const guest = await browser.newContext({ baseURL, javaScriptEnabled: false });
    try {
        const visitor = await guest.newPage();
        await visitor.goto(resortPath);
        await expectShell(visitor);
        const publicHistory = section(visitor, 'Operator History');
        await expect(publicHistory.getByRole('link', { name: operator, exact: true })).toHaveAttribute(
            'href',
            operatorPath,
        );
        await expect(publicHistory.getByRole('button', { name: 'Edit Operator History' })).toHaveCount(0);
    } finally {
        await guest.close();
    }
});

test('a Resort lists its Parks, and a Contributor can link and clear the Resort on a Park', async ({
    page,
    browser,
    baseURL,
}) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'trusted_contributor');
    const name = `Linked Resort ${crypto.randomUUID().slice(0, 8)}`;
    const resortPath = await createResort(page, name);
    const park = await addPark({ name: 'Resort Member Park', country: 'NO' });
    await page.goto(parkUrl(park));
    await changeParkResort(page, name);
    const link = section(page, 'Details').getByRole('link', { name, exact: true });
    await expect(link).toHaveAttribute('href', resortPath);
    await link.click();
    await expect(heading(page)).toHaveText(name);

    const guest = await browser.newContext({ baseURL, javaScriptEnabled: false });
    try {
        const ssr = await guest.newPage();
        await ssr.goto(resortPath);
        await expectShell(ssr);
        await expect(heading(ssr)).toHaveText(name);
        await expect(
            ssr.getByRole('list', { name: 'Parks in this Resort' }).getByRole('link', { name: park.name }),
        ).toHaveAttribute('href', parkUrl(park));
    } finally {
        await guest.close();
    }

    const parkLink = sheet(page)
        .getByRole('list', { name: 'Parks in this Resort' })
        .getByRole('link', { name: park.name });
    await expectShell(page);
    await expectAccessible(page);
    await page.setViewportSize({ width: 320, height: 640 });
    await page.emulateMedia({ colorScheme: 'dark' });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    expect((await parkLink.boundingBox())?.height).toBeGreaterThanOrEqual(44);
    await expectAccessible(page);
    await parkLink.click();
    await expect(heading(page)).toHaveText(park.name);
    await changeParkResort(page, 'No Resort');
    await expect(section(page, 'Details').getByText('No Resort', { exact: true })).toBeVisible();
    await page.goto(resortPath);
    await expect(section(page, 'Parks').getByText('No Parks yet.')).toBeVisible();
});

for (const move of [false, true]) {
    test(`keeps a ${move ? 'moved' : 'detached'} Park in the right browse branch after navigating away`, async ({
        page,
    }) => {
        await setUniqueClientIp(page);
        await signInContributor(page, 'trusted_contributor');
        const suffix = crypto.randomUUID().slice(0, 8);
        const former = `Former Resort ${suffix}`;
        const destination = move ? `New Resort ${suffix}` : 'No Resort';
        if (move) await createResort(page, destination);
        await createResort(page, former);
        const park = await addPark({ name: `Tree Member ${suffix}`, country: 'NO' });
        await page.goto(parkUrl(park));
        await changeParkResort(page, former);

        await page.goto('/');
        const browse = page.getByRole('navigation', { name: 'Browse' });
        await browse.getByRole('button', { name: 'Norway' }).click();
        await browse.getByRole('button', { name: `Parks at ${former}` }).click();
        const oldBranch = browse.getByRole('list', { name: `Parks at ${former}` });
        const oldPark = oldBranch.getByRole('link', { name: park.name });
        await oldPark.click();
        await changeParkResort(page, destination);
        await expect(oldPark).toHaveCount(0);

        await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Destinations' }).click();
        await expect(heading(page)).toHaveText('Destinations');
        const newBranch = browse.getByRole('list', {
            name: move ? `Parks at ${destination}` : 'Destinations in Norway',
        });
        await expect
            .poll(async () => ({
                former: await oldPark.count(),
                current: await newBranch.locator(':scope > li > div > a').filter({ hasText: park.name }).count(),
            }))
            .toEqual({ former: 0, current: 1 });
    });
}

test('a Resort’s public Revisions show why it was removed', async ({ page }) => {
    await setUniqueClientIp(page);
    await signInContributor(page, 'moderator');
    const name = `Removed Resort ${crypto.randomUUID().slice(0, 8)}`;
    const path = await createResort(page, name);
    await page.goto('/review?tab=recent');
    const card = sheet(page).getByRole('listitem', { name, exact: true });
    await card.getByRole('button', { name: 'Reject' }).click();
    await card.getByRole('textbox', { name: 'Reason' }).fill('Duplicate Resort');
    await card.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(card.getByRole('status').filter({ hasText: 'Rejected.' })).toHaveText(
        'Rejected. Reason: Duplicate Resort',
    );
    const response = await page.goto(path);
    expect(response?.status()).toBe(410);
    await expect(heading(page)).toHaveText('Resort removed');
    await expect(section(page, 'Revisions').getByRole('listitem')).toContainText(/rejected/i);
    await expect(section(page, 'Revisions').getByText('Duplicate Resort', { exact: true })).toBeVisible();
    await expectAccessible(page);
});

test('a removed Resort renders a 410 sheet with public Revisions', async ({ page }) => {
    await setUniqueClientIp(page);
    const { username } = await signInContributor(page, 'admin');
    const path = await createResort(page, `Removed Resort ${crypto.randomUUID().slice(0, 8)}`);
    const id = path.slice('/resorts/'.length, '/resorts/'.length + 36);
    moderate(['delete-resort', id, '--as', username, '--reason', 'Duplicate']);
    const response = await page.goto(path);
    expect(response?.status()).toBe(410);
    await expect(heading(page)).toHaveText('Resort removed');
    await expect(section(page, 'Revisions').getByRole('listitem')).toHaveCount(1);
    await expectShell(page);
    await page.emulateMedia({ colorScheme: 'light' });
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expectAccessible(page);
});
