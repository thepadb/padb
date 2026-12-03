import type { Page } from '@playwright/test';
import pg from 'pg';
import { newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { section, sheet } from './park-sheet';
import { addPark } from './seed';
import { databaseUrl } from './servers';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// A Contributor who accepted older contributor terms accepts the current ones before they edit, then goes back to their
// edit. See ADR 0013

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

/** Moves `username` back onto a version of the terms before the current one, as if the terms had since changed. */
async function putOnOldTerms(username: string) {
    const client = new pg.Client({ connectionString: databaseUrl });
    await client.connect();
    try {
        await client.query("UPDATE contributor SET terms_version = '2000-01-01' WHERE username = $1", [username]);
    } finally {
        await client.end();
    }
}

/** Onboards someone, then changes the terms under them, returning to the home page. */
async function onboardOnOldTerms(page: Page): Promise<string> {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await putOnOldTerms(username);
    return username;
}

const askedForTerms = (page: Page) =>
    page.getByRole('heading', { level: 1, name: 'The contributor terms have changed' });

/** Accepts the terms once the button shows, which it does once hydrated. */
async function acceptTerms(page: Page) {
    const accept = page
        .getByRole('form', { name: 'Accept the contributor terms' })
        .getByRole('button', { name: 'Accept and continue' });
    await expect(accept).toBeVisible();
    await accept.click();
}

test('opening /parks/new on old terms asks for the new ones, then returns to it', async ({ page }) => {
    await onboardOnOldTerms(page);
    await page.goto('/parks/new');
    await expect(page).toHaveURL('/accept-terms?redirect=%2Fparks%2Fnew');
    await expect(askedForTerms(page)).toBeVisible();
    await expect(page.getByRole('main')).toContainText('Your username is public.');
    await expectShell(page);

    await acceptTerms(page);
    await expect(page).toHaveURL('/parks/new');
    await expect(page.getByRole('form', { name: 'New Park' })).toBeVisible();
    // Accepted, not only passed by
    await page.reload();
    await expect(page.getByRole('form', { name: 'New Park' })).toBeVisible();
});

const termsDialog = (page: Page) => page.getByRole('dialog', { name: 'The contributor terms have changed' });

test("a pencil on a Park's sheet on old terms asks for the new ones in place, then opens its editor", async ({
    page,
}) => {
    const park = await addPark({ name: 'Terms Park', country: 'GB' });
    await onboardOnOldTerms(page);
    await page.goto(`/parks/${parkParam(park)}`);
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const dialog = termsDialog(page);
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('Your username is public.');
    await expectAccessible(page);

    await acceptTerms(page);
    await expect(dialog).toBeHidden();
    await expect(page).toHaveURL(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeVisible();
});

test('cancelling the terms leaves the sheet as it was, and asks again next time', async ({ page }) => {
    const park = await addPark({ name: 'Cancelled Terms Park', country: 'GB' });
    await onboardOnOldTerms(page);
    await page.goto(`/parks/${parkParam(park)}`);
    const pencil = sheet(page).getByRole('button', { name: 'Edit country' });
    await pencil.click();
    await termsDialog(page).getByRole('button', { name: 'Cancel' }).click();
    await expect(termsDialog(page)).toBeHidden();
    await expect(sheet(page).getByRole('form', { name: 'Change the country' })).toBeHidden();
    await expect(pencil).toBeFocused();
    await pencil.click();
    await expect(termsDialog(page)).toBeVisible();
});

test('a save refused for terms that changed since the page loaded asks for them, then saves the edit as it was', async ({
    page,
}) => {
    const park = await addPark({ name: 'Changed Terms Park', country: 'GB' });
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await page.goto(`/parks/${parkParam(park)}`);
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await expect(form).toBeVisible();

    await putOnOldTerms(username);
    await sheet(page).getByRole('combobox', { name: 'New country' }).fill('irel');
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(termsDialog(page)).toBeVisible();

    await acceptTerms(page);
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
    await page.reload();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
});

test('a username change on old terms asks for the new ones, then changes it', async ({ page }) => {
    await onboardOnOldTerms(page);
    await page.goto('/settings');
    const form = page.getByRole('form', { name: 'Change username' });
    const change = form.getByRole('button', { name: 'Change username' });
    await expect(change).toBeVisible();
    const renamed = newUsername();
    await form.getByLabel('Username').fill(renamed);
    await change.click();
    await expect(termsDialog(page)).toBeVisible();

    await acceptTerms(page);
    await expect(section(page, 'Username').getByRole('status')).toHaveText(`Your username is now ${renamed}.`);
});

test('someone on the current terms is never asked for them', async ({ page }) => {
    await onboard(page, newEmail());
    await page.goto('/accept-terms?redirect=%2Fparks%2Fnew');
    await expect(page).toHaveURL('/parks/new');
});

test('asking for the new terms passes axe', async ({ page }) => {
    await onboardOnOldTerms(page);
    await page.goto('/accept-terms');
    await expect(askedForTerms(page)).toBeVisible();
    await expectAccessible(page);
});
