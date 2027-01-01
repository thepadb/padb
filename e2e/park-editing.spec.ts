import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { password, register, verifyEmail } from './account';
import { expectAccessible } from './expectations';
import { section } from './park-sheet';
import { addPark, setReviewFixture } from './seed';

async function onboard(page: Page) {
    const username = `Editor-${crypto.randomUUID().slice(0, 8)}`;
    const email = `${username}@example.test`;
    await verifyEmail(page, await register(page, email));
    await page.getByLabel('Username').fill(username);
    await page.getByLabel('New password').fill(password);
    await page.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
    await page.getByRole('button', { name: 'Finish onboarding' }).click();
    await expect(newParkLink(page)).toBeVisible();
    setReviewFixture(username, 'contributor', true);
    return { username, email };
}

function newParkLink(page: Page) {
    return page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'New Park', exact: true });
}

async function chooseCountry(page: Page, label: string, country: string) {
    await page.getByRole('combobox', { name: label }).fill(country);
    await page.getByRole('option', { name: country, exact: true }).click();
}

test('a Contributor creates a Park after correcting errors beside the fields', async ({ page }) => {
    await onboard(page);
    await newParkLink(page).click();
    await expect(page).toHaveURL('/parks/new');
    const form = page.getByRole('form', { name: 'New Park' });
    const name = form.getByLabel('Name');
    await name.fill('   ');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(name).toHaveAccessibleDescription(/Enter the Park’s name/);
    await expect(form.getByRole('combobox', { name: 'Country' })).toHaveAccessibleDescription(
        /Choose the Park’s country/,
    );
    await expectAccessible(page);
    const parkName = `Created Park ${crypto.randomUUID().slice(0, 8)}`;
    await name.fill(parkName);
    await chooseCountry(page, 'Country', 'France');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(page).toHaveURL(/\/parks\/[0-9a-f-]{36}-created-park-[0-9a-f]{8}$/);
    await expect(page.getByRole('heading', { name: parkName })).toBeVisible();
    await expect(page.getByRole('definition')).toHaveText('France');
    await expect(page.getByRole('row', { name: parkName })).toBeVisible();
});

test('the Parks breadcrumb on New Park is a 44px touch target', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await onboard(page);
    await newParkLink(page).click();
    const breadcrumb = page.getByRole('navigation', { name: 'Breadcrumb' }).getByRole('link', { name: 'Parks' });
    await expect(breadcrumb).toBeVisible();
    const box = await breadcrumb.boundingBox();
    expect(box?.width).toBeGreaterThanOrEqual(44);
    expect(box?.height).toBeGreaterThanOrEqual(44);
});

test('a Contributor creates a Park with its first Status and Partial Date', async ({ page }) => {
    await onboard(page);
    await newParkLink(page).click();
    const form = page.getByRole('form', { name: 'New Park' });
    const name = `Park with Status ${crypto.randomUUID().slice(0, 8)}`;
    await form.getByLabel('Name').fill(name);
    await chooseCountry(page, 'Country', 'France');
    await form.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Operating', exact: true }).click();
    await form.getByRole('button', { name: 'From Choose a date' }).click();
    const picker = page.getByRole('dialog');
    const year = String(new Date().getFullYear());
    await picker.getByRole('button', { name: year, exact: true }).click();
    await picker.getByRole('button', { name: 'Save', exact: true }).click();
    await form.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByRole('heading', { name })).toBeVisible();
    await expect(
        section(page, 'Status History').getByRole('row', { name: new RegExp(`Operating.*${year}`) }),
    ).toBeVisible();
});

test('renaming adds to Name History and fixing a mistake corrects its last entry', async ({ page }) => {
    await onboard(page);
    const park = await addPark({ name: 'Original Park', country: 'GB-ENG' });
    const suffix = park.name.slice(-8);
    const typo = `New Prak ${suffix}`;
    const corrected = `New Park ${suffix}`;
    await page.goto(`/parks/${park.id}`);
    const pencil = page.getByRole('button', { name: 'Edit name', exact: true });
    await pencil.click();
    await page.getByRole('button', { name: 'It was renamed' }).click();
    const rename = page.getByRole('form', { name: 'Rename' });
    await expect(rename.getByRole('deletion')).toHaveText(`Currently ${park.name}`);
    const name = rename.getByLabel('New name');
    await expect(name).toBeFocused();
    await expect(name).toHaveValue(park.name);
    await expectAccessible(page);
    await name.fill(typo);
    await rename.getByRole('button', { name: 'Save' }).click();
    await expect(page.getByRole('heading', { name: typo })).toBeVisible();
    await expect(pencil).toBeFocused();

    await pencil.click();
    await page.getByRole('button', { name: 'Fix a mistake' }).click();
    const correct = page.getByRole('form', { name: 'Fix the name' });
    await expectAccessible(page);
    await correct.getByLabel('Name').fill('');
    await correct.getByRole('button', { name: 'Save' }).click();
    await expect(correct.getByLabel('Name')).toHaveAccessibleDescription(/Enter the Park’s name/);
    await correct.getByRole('button', { name: 'Cancel' }).click();
    await expect(pencil).toBeFocused();
    await expect(page.getByRole('heading', { name: typo })).toBeVisible();

    await pencil.click();
    await page.getByRole('button', { name: 'Fix a mistake' }).click();
    await correct.getByLabel('Name').fill(corrected);
    await correct.getByRole('button', { name: 'Save' }).click();
    await expect(page.getByRole('heading', { name: corrected })).toBeVisible();
    await expect(page.getByRole('row', { name: park.name })).toBeVisible();
    await expect(page.getByRole('row', { name: corrected })).toBeVisible();
    await expect(page.getByRole('row', { name: typo })).toHaveCount(0);
});

test('changing Country updates the same sheet and puts the newest Revision first', async ({ page }) => {
    const { username } = await onboard(page);
    const park = await addPark({ name: 'Country Park', country: 'GB-ENG' });
    await page.goto(`/parks/${park.id}`);
    const pencil = page.getByRole('button', { name: 'Edit country' });
    await pencil.click();
    const form = page.getByRole('form', { name: 'Change the country' });
    await expect(form.getByRole('deletion')).toHaveText('Currently England');
    await expect(form.getByRole('combobox', { name: 'New country' })).toBeFocused();
    await expectAccessible(page);
    await chooseCountry(page, 'New country', 'Ireland');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    await expect(page).toHaveURL(`/parks/${park.id}`);
    await page.reload();
    await expect(page.getByRole('definition')).toHaveText('Ireland');
    await pencil.click();
    await chooseCountry(page, 'New country', 'France');
    await form.getByRole('button', { name: 'Save' }).click();
    const revisions = page.locator('section').filter({ has: page.getByRole('heading', { name: 'Revisions' }) });
    await expect(revisions.getByRole('listitem')).toHaveCount(2);
    await expect(revisions.getByRole('listitem').first()).toContainText(username);
    await expect(revisions.getByRole('listitem').first()).toContainText(/Saved .*accepted/);
    await expectAccessible(page);
});

test('visitors cannot edit and sign in returns a Contributor to New Park', async ({ page, browser, baseURL }) => {
    const { email } = await onboard(page);
    const context = await browser.newContext({ baseURL });
    const guest = await context.newPage();
    const park = await addPark({ name: 'Read Only Park', country: 'GB-ENG' });
    await guest.goto(`/parks/${park.id}`);
    await expect(guest.getByRole('heading', { name: park.name })).toBeVisible();
    await expect(guest.getByRole('button', { name: /^Edit/ })).toHaveCount(0);
    await expect(newParkLink(guest)).toHaveCount(0);
    await guest.goto('/parks/new');
    await expect(guest).toHaveURL('/sign-in?redirect=%2Fparks%2Fnew');
    await guest.getByLabel('Email address').fill(email);
    await guest.getByLabel('Password', { exact: true }).fill(password);
    await guest.getByRole('button', { name: 'Sign in', exact: true }).click();
    await expect(guest.getByRole('form', { name: 'New Park' })).toBeVisible();
    await context.close();
});

test('New Park sends an un-onboarded user to Welcome', async ({ page }) => {
    await verifyEmail(page, await register(page, `editor-${crypto.randomUUID()}@example.test`));
    const park = await addPark({ name: 'Read Only Park', country: 'GB-ENG' });
    await page.goto(`/parks/${park.id}`);
    await expect(page).toHaveURL(`/welcome?redirect=%2Fparks%2F${park.id}`);
    await expect(newParkLink(page)).toHaveCount(0);
    await page.goto('/parks/new');
    await expect(page).toHaveURL('/welcome?redirect=%2Fparks%2Fnew');
    await expect(newParkLink(page)).toHaveCount(0);
});
