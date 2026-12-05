import type { Browser, Page } from '@playwright/test';
import { newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible } from './expectations';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// A Park's sheet ends with its Revisions, newest first, for anyone to read: who saved each, when, its state, and any
// reason it was Rejected. See ADR 0012, ADR 0014 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const revisions = (page: Page) => sheet(page).getByRole('list', { name: 'Revisions' }).getByRole('listitem');

/** Today, as the sheet words a day. */
const today = () =>
    new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** A page in a browser of its own, signed in as a new Contributor, in review unless `pastReview`. */
async function contributor(browser: Browser, pastReview = false) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await (pastReview ? onboardPastReview : onboard)(page, newEmail(), username);
    return { page, username };
}

/** Changes the sheet's country to the first matching `typed`, and saves. */
async function changeCountry(page: Page, typed: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
}

test('a Park’s sheet lists its Revisions, newest first, with who, when, state and any reason', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Storied Park', country: 'GB' });
    const author = await contributor(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await changeCountry(author.page, 'fran');
    await changeCountry(author.page, 'germ');
    // The author Withdraws their second edit, the middle one of the three
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    await mine.nth(1).getByRole('button', { name: 'Withdraw' }).click();
    await expect(mine.nth(1).getByRole('status')).toHaveText('Withdrawn.');
    await author.page.context().close();

    // A Trusted Contributor Rejects the first with a reason, then saves an edit of their own, which goes live
    const reviewer = await contributor(browser, true);
    await admin(['set-role', reviewer.username, 'trusted_contributor']);
    await reviewer.page.goto('/review');
    const first = sheet(reviewer.page)
        .getByRole('list', { name: 'Pending Revisions' })
        .getByRole('listitem', { name: park.name })
        .first();
    await first.getByRole('button', { name: 'Reject' }).click();
    const form = first.getByRole('form', { name: 'Reject' });
    await form.getByRole('textbox', { name: 'Reason' }).fill('No source for this.');
    await form.getByRole('button', { name: 'Reject' }).click();
    await expect(first.getByRole('status')).toContainText('Rejected.');
    await reviewer.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(reviewer.page, 'spai');
    await reviewer.page.context().close();

    // Anyone, signed out, reads the history
    await page.goto(`/parks/${parkParam(park)}`);
    const listed = revisions(page);
    await expect(listed).toHaveCount(5);
    await expect(listed).toContainText([
        `By ${reviewer.username}`,
        `By ${author.username}`,
        `By ${author.username}`,
        `By ${author.username}`,
        'By system',
    ]);
    await expect(listed).toContainText(['Accepted', 'Awaiting review', 'Withdrawn', 'Rejected', 'Accepted']);
    await expect(listed).toContainText(Array(5).fill(`Saved ${today()}`));
    await expect(listed.nth(3)).toContainText('Reason: No source for this.');
    // Only a Rejection by someone else gives a reason here, and a Withdrawal isn't called Rejected
    await expect(listed.nth(2)).not.toContainText('Reason:');
    await expect(listed.nth(2)).not.toContainText('Rejected');
    await expectAccessible(page);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('the Revisions section passes axe', async ({ page, browser }) => {
            const park = await addPark({ name: 'Narrow Storied Park', country: 'GB' });
            const author = await contributor(browser);
            await author.page.goto(`/parks/${parkParam(park)}`);
            await changeCountry(author.page, 'irel');
            await author.page.context().close();
            await page.goto(`/parks/${parkParam(park)}`);
            await expect(revisions(page)).toHaveCount(2);
            await expectAccessible(page);
        });
    });
}
