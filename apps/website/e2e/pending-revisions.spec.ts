import type { Page } from '@playwright/test';
import { newClientAddress, onboard, onboardPastReview, signOut } from './accounts';
import { expectAccessible } from './expectations';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// A Contributor in review's saves are Pending: the sheet says they await review, a new Park waits in "Your
// Revisions", and nobody else sees either. See ADR 0013 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const notice = (page: Page) => sheet(page).getByRole('status').filter({ hasText: 'awaiting review' });
const countryFact = (page: Page) => sheet(page).getByRole('definition');
const yourRevisions = (page: Page) => page.getByRole('list', { name: 'Your Revisions' });

/** Changes the sheet's country to the first matching `typed`, and saves. */
async function changeCountry(page: Page, typed: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

test('a save in review says it awaits review, on the sheet, and changes nothing anyone sees', async ({ page }) => {
    const park = await addPark({ name: 'Pending Park', country: 'GB' });
    await onboard(page, newEmail());
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(notice(page)).toHaveCount(0);

    await changeCountry(page, 'irel');
    await expect(notice(page)).toHaveText(
        'Your edit to this Park is awaiting review. Until it’s accepted, only you know about it.',
    );
    await expect(countryFact(page)).toHaveText('United Kingdom');
    await expectAccessible(page);

    // A second save changes what the notice says, so it's announced again
    await changeCountry(page, 'fran');
    await expect(notice(page)).toHaveText(
        'Your 2 edits to this Park are awaiting review. Until they’re accepted, only you know about them.',
    );
    await page.reload();
    await expect(notice(page)).toContainText('Your 2 edits');

    await signOut(page);
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(countryFact(page)).toHaveText('United Kingdom');
    await expect(notice(page)).toHaveCount(0);
});

test('a Park created in review waits in Your Revisions', async ({ page }) => {
    await onboard(page, newEmail());
    await page.goto('/parks/new');
    const form = page.getByRole('form', { name: 'New Park' });
    // Shown once hydrated, before which the country can't be chosen
    await expect(form.getByRole('button', { name: 'Save' })).toBeVisible();
    const name = `Awaited Park ${crypto.randomUUID().slice(0, 8)}`;
    await form.getByLabel('Name').fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('fran');
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(page).toHaveURL('/settings?created=pending#your-revisions');
    await expect(page.getByRole('status').filter({ hasText: 'Your new Park is awaiting review.' })).toBeVisible();
    const revision = yourRevisions(page).getByRole('listitem');
    await expect(revision).toHaveCount(1);
    await expect(revision).toContainText(name);
    await expect(revision).toContainText('Awaiting review');
    await expectAccessible(page);

    // Not listed, as it doesn't exist until it's accepted
    await page.goto('/parks');
    await expect(sheet(page).getByRole('link', { name })).toHaveCount(0);
});

test('a Contributor withdraws a Pending Revision from Your Revisions', async ({ page }) => {
    const park = await addPark({ name: 'Withdrawn Park', country: 'GB' });
    await onboard(page, newEmail());
    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'irel');

    await page.goto('/settings');
    const revision = yourRevisions(page).getByRole('listitem');
    await expect(revision).toContainText('Awaiting review');
    await revision.getByRole('button', { name: 'Withdraw' }).click();
    await expect(revision.getByRole('status')).toHaveText('Withdrawn.');
    await expect(revision).toContainText('Rejected');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Withdraw' })).toHaveCount(0);
    await expectAccessible(page);

    // Never applied, and no longer awaiting review
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(countryFact(page)).toHaveText('United Kingdom');
    await expect(notice(page)).toHaveCount(0);
});

test('Your Revisions shows each save, newest first, with its state', async ({ page }) => {
    const park = await addPark({ name: 'Revised Park', country: 'GB' });
    await onboardPastReview(page, newEmail());
    await page.goto('/settings');
    await expect(page.getByText('You haven’t made any edits yet.')).toBeVisible();

    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'irel');
    await expect(countryFact(page)).toHaveText('Ireland');
    await expect(notice(page)).toHaveCount(0);

    await page.goto('/settings');
    const revision = yourRevisions(page).getByRole('listitem');
    await expect(revision).toHaveCount(1);
    await expect(revision).toContainText(park.name);
    await expect(revision).toContainText('Accepted');
    await expect(revision).toContainText(/Saved \d{1,2} \w+ \d{4}/);
    // Only Pending Revisions can be withdrawn
    await expect(revision.getByRole('button', { name: 'Withdraw' })).toHaveCount(0);
    await expectAccessible(page);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('the sheet notice and Your Revisions pass axe', async ({ page }) => {
            const park = await addPark({ name: 'Narrow Pending Park', country: 'GB' });
            await onboard(page, newEmail());
            await page.goto(`/parks/${parkParam(park)}`);
            await changeCountry(page, 'irel');
            await expect(notice(page)).toBeVisible();
            await expectAccessible(page);
            await page.goto('/settings');
            await expect(yourRevisions(page).getByRole('listitem')).toHaveCount(1);
            await expectAccessible(page);
        });
    });
}
