import { newClientAddress, newUsername, onboardPastReview } from './accounts';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

test('a Contributor banned while signed in is told so when they save, and saves again once unbanned', async ({
    page,
}) => {
    const park = await addPark({ name: 'Banned Park', country: 'GB' });
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await admin(['ban', username]);
    await page.goto(`/parks/${parkParam(park)}`);

    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await sheet(page).getByRole('combobox', { name: 'New country' }).fill('irel');
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('alert')).toHaveText('Your account is banned from editing.');

    await admin(['unban', username]);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
});
