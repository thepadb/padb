import type { Browser, Page } from '@playwright/test';
import { accountMenuButton, header, newClientAddress, newUsername, onboard, onboardPastReview } from './accounts';
import { expectAccessible, expectShell } from './expectations';
import { newEmail } from './mail';
import { sheet } from './park-sheet';
import { addPark, admin } from './seed';
import { expect, test } from './test';
import { parkParam } from '@/lib/park';

// Reviewing Revisions on /review: linked for Trusted Contributors and above, who Reject Pending and recent Accepted
// ones, with Accept and Promote, and Demote, for Moderators and Admins, and read recent Rejections.
// See ADR 0003, ADR 0012, ADR 0013 and docs/agents/design.md

// Rate limits count per client address, so each test comes from its own
test.beforeEach(async ({ page }) => {
    await page.setExtraHTTPHeaders({ 'x-forwarded-for': newClientAddress() });
});

const reviewLink = (page: Page) =>
    header(page).getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' });
const pending = (page: Page) => sheet(page).getByRole('list', { name: 'Pending Revisions' });
/** The Pending Revision of the record named `name`. */
const revisionOf = (page: Page, name: string) => pending(page).getByRole('listitem', { name });
const recent = (page: Page) => sheet(page).getByRole('list', { name: 'Recent Revisions' });
/** The Accepted edits, not the creation, of the record named `name`, on the Recent tab. */
const editsOf = (page: Page, name: string) =>
    recent(page).getByRole('listitem', { name }).filter({ hasNotText: 'New Park' });

const rejectedList = (page: Page) => sheet(page).getByRole('list', { name: 'Rejected Revisions' });

/** Today, as the review page words a day. */
const today = () =>
    new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** Goes to the Recent tab of /review, once hydrated, before which choosing a tab does nothing. */
async function openRecent(page: Page) {
    await page.goto('/review');
    await expect(accountMenuButton(page)).toBeVisible();
    await chooseTab(page, 'Recent');
}

async function chooseTab(page: Page, name: 'Pending' | 'Recent' | 'Rejected') {
    await sheet(page).getByRole('tab', { name }).click();
    await expect(sheet(page).getByRole('tab', { name, selected: true })).toBeVisible();
}

/** A page in a browser of its own, signed in as a new Contributor past review, so their saves go live. */
async function editor(browser: Browser) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    return { page, username };
}

/** Onboards on `page` with `role`, past review, returning the username. */
async function onboardAs(page: Page, role: 'trusted_contributor' | 'moderator' | 'admin') {
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await admin(['set-role', username, role]);
    return username;
}

/** A page in a browser of its own, signed in as a new Contributor in review, so their saves are Pending. */
async function newcomer(browser: Browser) {
    const context = await browser.newContext({ extraHTTPHeaders: { 'x-forwarded-for': newClientAddress() } });
    const page = await context.newPage();
    const username = newUsername();
    await onboard(page, newEmail(), username);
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

/** Creates a Park named `name` in France from /parks/new. */
async function createPark(page: Page, name: string) {
    await page.goto('/parks/new');
    const form = page.getByRole('form', { name: 'New Park' });
    // Shown once hydrated, before which the country can't be chosen
    await expect(form.getByRole('button', { name: 'Save' })).toBeVisible();
    await form.getByLabel('Name').fill(name);
    await form.getByRole('combobox', { name: 'Country' }).fill('fran');
    await page.getByRole('listbox').getByRole('option').first().click();
    await form.getByRole('button', { name: 'Save' }).click();
}

test('Review is linked only for Trusted Contributors and above, who see Pending Revisions without Accept', async ({
    page,
}) => {
    const username = newUsername();
    await onboardPastReview(page, newEmail(), username);
    await expect(reviewLink(page)).toHaveCount(0);
    await page.goto('/review');
    await expect(page).toHaveURL('/');

    await admin(['set-role', username, 'trusted_contributor']);
    await page.reload();
    await reviewLink(page).click();
    await expect(page).toHaveURL('/review');
    await expect(sheet(page).getByRole('heading', { level: 1, name: 'Review' })).toBeVisible();
    await expect(sheet(page).getByRole('tab', { name: 'Pending', selected: true })).toBeVisible();
    await expectShell(page);
    await expect(sheet(page).getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await expect(sheet(page).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
});

test('a Moderator sees an edit before, proposed and now, and Accepts it, skipping a field changed since', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Reviewed Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    await expect(revision).toContainText(`By ${author.username} (0 Accepted, 0 Rejected)`);
    const country = revision.getByRole('region', { name: 'Country' });
    await expect(country).toContainText('BeforeUnited Kingdom');
    await expect(country).toContainText('ProposedIreland');
    await expect(country).toContainText('CurrentUnited Kingdom');
    await expectAccessible(page);

    // Since: the Moderator changes the country themselves, so the Revision's is Superseded
    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'fran');
    await page.goto('/review');
    await expect(revision.getByRole('region', { name: 'Country' })).toContainText('France(changed since');
    // Its only change, so Accepting applies nothing, but still counts for its Contributor
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveAccessibleDescription(
        `Every change here has been changed since, so Accepting applies nothing. It still counts towards ${author.username} passing review.`,
    );
    await revision.getByRole('button', { name: 'Accept' }).click();
    await expect(revision.getByRole('status')).toHaveText('Accepted. Not applied, as it changed since: Country.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await expectAccessible(page);

    await page.goto('/review');
    await expect(revisionOf(page, park.name)).toHaveCount(0);
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    await expect(mine).toContainText('Accepted');
    await expect(mine).toContainText('Not applied, as it changed since: Country.');
    await author.page.context().close();
});

test('Accepting a new Park makes it public', async ({ page, browser }) => {
    const author = await newcomer(browser);
    const name = `Accepted Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(author.page, name);
    await expect(author.page).toHaveURL('/settings?created=pending#your-revisions');

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, name);
    await expect(revision).toContainText('New Park');
    await expect(revision.getByRole('region', { name: 'Name', exact: true })).toContainText(
        `BeforeNoneProposed${name}CurrentNone yet`,
    );
    await revision.getByRole('button', { name: 'Accept' }).click();
    await expect(revision.getByRole('status')).toHaveText('Accepted.');

    // Its name now links to its page
    await revision.getByRole('link', { name }).click();
    await expect(sheet(page).getByRole('heading', { level: 1, name })).toBeVisible();
    await author.page.reload();
    await expect(author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem')).toContainText(
        'Accepted',
    );
    await author.page.context().close();
});

test('a Trusted Contributor Rejects a Pending Revision with a reason, which its author sees', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Rejected Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');

    await onboardAs(page, 'trusted_contributor');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    await expect(revision.getByRole('button', { name: 'Accept' })).toHaveCount(0);
    await revision.getByRole('button', { name: 'Reject' }).click();
    const form = revision.getByRole('form', { name: 'Reject' });
    const reason = form.getByRole('textbox', { name: 'Reason' });
    await expect(reason).toBeFocused();
    await expect(reason).toHaveAccessibleDescription(`Optional. ${author.username} and anyone else can read it.`);
    await expectAccessible(page);

    // Cancel leaves it as it was, focus back on Reject
    await form.getByRole('button', { name: 'Cancel' }).click();
    await expect(form).toHaveCount(0);
    await expect(revision.getByRole('button', { name: 'Reject' })).toBeFocused();

    await revision.getByRole('button', { name: 'Reject' }).click();
    await form.getByRole('textbox', { name: 'Reason' }).fill('Alton Towers is in England.');
    await form.getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status')).toHaveText('Rejected. Reason: Alton Towers is in England.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveCount(0);
    await expectAccessible(page);

    await page.goto('/review');
    await expect(revisionOf(page, park.name)).toHaveCount(0);
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem');
    await expect(mine).toContainText('Rejected');
    await expect(mine).toContainText('Reason: Alton Towers is in England.');
    await author.page.context().close();
});

test('a Moderator can’t Accept their own Revision, but can Withdraw it', async ({ page }) => {
    const username = newUsername();
    // Still in review, so their saves are Pending
    await onboard(page, newEmail(), username);
    await admin(['set-role', username, 'moderator']);
    const name = `Own Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(page, name);
    await page.goto('/review');
    await expect(revisionOf(page, name)).toBeVisible();
    await expect(revisionOf(page, name).getByRole('button', { name: 'Accept' })).toHaveCount(0);
    // Their own, so it's Withdrawn, never Rejected
    const revision = revisionOf(page, name);
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveCount(0);
    await revision.getByRole('button', { name: 'Withdraw' }).click();
    await expect(revision.getByRole('status')).toHaveText('Withdrawn.');
    await expect(revision).toBeFocused();
    await expect(revision.getByRole('button', { name: 'Withdraw' })).toHaveCount(0);
    await expectAccessible(page);
});

test('the Recent tab lists Accepted edits, and Rejecting one sets it back', async ({ page, browser }) => {
    const park = await addPark({ name: 'Vandalised Park', country: 'GB' });
    const author = await editor(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await expect(sheet(author.page).getByRole('definition')).toHaveText('Ireland');

    await onboardAs(page, 'trusted_contributor');
    await openRecent(page);
    const revision = editsOf(page, park.name);
    await expect(revision).toContainText(`By ${author.username} (1 Accepted, 0 Rejected)`);
    const country = revision.getByRole('region', { name: 'Country' });
    await expect(country).toContainText('BeforeUnited Kingdom');
    await expect(country).toContainText('AfterIreland');
    await expect(country).toContainText('CurrentIreland');
    // Only Moderators and Admins Remove a Park by Rejecting its creation, or Demote anyone
    await expect(
        recent(page).getByRole('listitem', { name: park.name }).filter({ hasText: 'New Park' }).getByRole('button'),
    ).toHaveCount(0);
    await expect(revision.getByRole('button', { name: /^Demote/ })).toHaveCount(0);
    await expectAccessible(page);

    await revision.getByRole('button', { name: 'Reject' }).click();
    await revision.getByRole('textbox', { name: 'Reason' }).fill('Vandalism');
    await revision.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status').filter({ hasText: 'Rejected' })).toHaveText(
        'Rejected. Reason: Vandalism',
    );
    await expect(revision).toBeFocused();
    await expectAccessible(page);
    // It stays Rejected when the tabs are switched
    await chooseTab(page, 'Pending');
    await chooseTab(page, 'Recent');
    await expect(revision.getByRole('status').filter({ hasText: 'Rejected' })).toHaveText(
        'Rejected. Reason: Vandalism',
    );
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveCount(0);

    await page.goto(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('definition')).toHaveText('United Kingdom');
    await author.page.goto('/settings');
    const mine = author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem').first();
    await expect(mine).toContainText('Rejected');
    await expect(mine).toContainText('Reason: Vandalism');
    await author.page.context().close();
});

test('a Moderator Rejecting an Accepted creation removes the Park, whose page says so', async ({ page }) => {
    const park = await addPark({ name: 'Spam Park', country: 'GB' });
    await onboardAs(page, 'moderator');
    await openRecent(page);
    const creation = recent(page).getByRole('listitem', { name: park.name }).filter({ hasText: 'New Park' });

    await creation.getByRole('button', { name: 'Reject' }).click();
    const form = creation.getByRole('form', { name: 'Reject' });
    await expect(form).toContainText(`This created ${park.name}, so Rejecting it removes ${park.name} for everyone.`);
    await expectAccessible(page);
    await form.getByRole('textbox', { name: 'Reason' }).fill('Spam');
    await form.getByRole('button', { name: 'Reject' }).click();
    await expect(creation.getByRole('status').filter({ hasText: 'Rejected' })).toHaveText(
        `Rejected. ${park.name} is removed. Reason: Spam`,
    );
    await expect(creation).toBeFocused();
    // Its page is gone, so it's no longer linked
    await expect(creation.getByRole('link', { name: park.name })).toHaveCount(0);
    await expectAccessible(page);

    const response = await page.goto(`/parks/${parkParam(park)}`);
    expect(response?.status()).toBe(410);
    const main = page.getByRole('main');
    await expect(main.getByRole('heading', { level: 1, name: 'Removed' })).toBeVisible();
    await expect(main).toContainText(`This Park was removed on ${today()}.`);
    await expectShell(page);
    await expectAccessible(page);
});

test('removing a Park Rejects its Pending Revisions with it, leaving none to review', async ({ page, browser }) => {
    const park = await addPark({ name: 'Doomed Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await onboardAs(page, 'moderator');
    await openRecent(page);
    const creation = recent(page).getByRole('listitem', { name: park.name }).filter({ hasText: 'New Park' });
    await creation.getByRole('button', { name: 'Reject' }).click();
    await creation.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(creation.getByRole('status').filter({ hasText: 'Rejected' })).toBeVisible();

    // Its Pending Revision can no longer be Accepted, so it's Rejected with the Park and left out of the queue. See
    // ADR 0012
    await page.goto('/review');
    await expect(accountMenuButton(page)).toBeVisible();
    await expect(revisionOf(page, 'A removed Park')).toHaveCount(0);
    await expect(revisionOf(page, park.name)).toHaveCount(0);
    await author.page.goto('/settings');
    await expect(author.page.getByRole('list', { name: 'Your Revisions' }).getByRole('listitem')).toContainText(
        'Rejected',
    );
    await author.page.context().close();
});

test('Rejecting an Accepted edit leaves a field changed since', async ({ page }) => {
    const park = await addPark({ name: 'Edited Again Park', country: 'GB' });
    const username = await onboardAs(page, 'trusted_contributor');
    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'irel');
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
    await changeCountry(page, 'fran');
    await expect(sheet(page).getByRole('definition')).toHaveText('France');

    await openRecent(page);
    // The older edit, to Ireland
    const revision = editsOf(page, park.name).filter({ hasText: 'AfterIreland' });
    await expect(revision.getByRole('region', { name: 'Country' })).toContainText(
        'France(changed since, so Rejecting leaves it)',
    );
    await expect(revision.getByRole('button', { name: 'Reject' })).toHaveAccessibleDescription(
        `Every change here has been changed since, so Rejecting sets nothing back. It still counts against ${username}.`,
    );
    await revision.getByRole('button', { name: 'Reject' }).click();
    await revision.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status').filter({ hasText: 'Rejected' })).toHaveText(
        'Rejected. Left as it is, as it changed since: Country.',
    );

    await page.goto(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('definition')).toHaveText('France');
});

test('a Moderator Rejects then Demotes a Contributor from Recent, so their next save is Pending', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Demoted Park', country: 'GB' });
    const author = await editor(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await expect(sheet(author.page).getByRole('definition')).toHaveText('Ireland');

    await onboardAs(page, 'moderator');
    await openRecent(page);
    const revision = editsOf(page, park.name);
    const demote = revision.getByRole('button', { name: `Demote ${author.username}` });
    // Beside Reject, and still there once it's Rejected, as a bad edit is often why
    await revision.getByRole('button', { name: 'Reject' }).click();
    await revision.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status').filter({ hasText: 'Rejected.' })).toBeVisible();
    await demote.click();
    await expect(revision.getByRole('status').filter({ hasText: 'Demoted' })).toHaveText(
        `${author.username} is Demoted. Their next save will be Pending.`,
    );
    await expect(revision).toBeFocused();
    await expect(demote).toHaveCount(0);
    await expectAccessible(page);

    // Their next save is Pending, and Pending offers Promote for them again
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'fran');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();
    await author.page.context().close();
    await page.reload();
    await expect(revisionOf(page, park.name).getByRole('button', { name: `Promote ${author.username}` })).toBeVisible();
});

test('a Moderator isn’t offered Demote on their own Revision', async ({ page }) => {
    const park = await addPark({ name: 'Own Demote Park', country: 'GB' });
    await onboardAs(page, 'moderator');
    await page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(page, 'irel');
    await expect(sheet(page).getByRole('definition')).toHaveText('Ireland');
    await openRecent(page);
    const revision = editsOf(page, park.name);
    await expect(revision.getByRole('button', { name: 'Reject' })).toBeVisible();
    await expect(revision.getByRole('button', { name: /^Demote/ })).toHaveCount(0);
});

test('a Revision Accepted from Pending shows on Recent, ready to Reject', async ({ page, browser }) => {
    const park = await addPark({ name: 'Accepted Then Recent Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await author.page.context().close();

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    await expect(accountMenuButton(page)).toBeVisible();
    // Opened first, so Recent was shown before the Accept
    await chooseTab(page, 'Recent');
    await expect(editsOf(page, park.name)).toHaveCount(0);
    await chooseTab(page, 'Pending');
    await revisionOf(page, park.name).getByRole('button', { name: 'Accept' }).click();
    await expect(revisionOf(page, park.name).getByRole('status').filter({ hasText: 'Accepted' })).toBeVisible();

    await chooseTab(page, 'Recent');
    await expect(editsOf(page, park.name).getByRole('button', { name: 'Reject' })).toBeVisible();
});

test('a Moderator promotes a Contributor, whose Pending Revisions stay Pending while their next save goes live', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Promotion Park', country: 'GB' });
    const author = await newcomer(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    const created = `Promoted Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(author.page, created);
    await expect(author.page).toHaveURL('/settings?created=pending#your-revisions');

    await onboardAs(page, 'moderator');
    await page.goto('/review');
    const revision = revisionOf(page, park.name);
    const promote = revision.getByRole('button', { name: `Promote ${author.username}` });
    await expect(revisionOf(page, created).getByRole('button', { name: `Promote ${author.username}` })).toBeVisible();
    await promote.click();

    await expect(revision.getByRole('status').filter({ hasText: 'passed review' })).toHaveText(
        `${author.username} has passed review. Their next save goes live; these Revisions stay Pending.`,
    );
    await expect(revision).toBeFocused();
    await expect(promote).toHaveCount(0);
    // Promoted once, so offered on none of their Revisions
    await expect(revisionOf(page, created).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
    await expectAccessible(page);

    await page.reload();
    await expect(revisionOf(page, park.name)).toBeVisible();
    await expect(revisionOf(page, created)).toBeVisible();
    await expect(sheet(page).getByRole('button', { name: `Promote ${author.username}` })).toHaveCount(0);

    // Their next save goes live, while their earlier one still awaits review
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'fran');
    await expect(sheet(author.page)).toContainText('France');
    await expect(sheet(author.page).getByRole('status').filter({ hasText: 'awaiting review' })).toBeVisible();
    await author.page.context().close();
});

test('a Moderator isn’t offered Promote on their own Revision', async ({ page }) => {
    const username = newUsername();
    await onboard(page, newEmail(), username);
    await admin(['set-role', username, 'moderator']);
    const name = `Own Promotion Park ${crypto.randomUUID().slice(0, 8)}`;
    await createPark(page, name);
    await page.goto('/review');
    await expect(revisionOf(page, name)).toBeVisible();
    await expect(revisionOf(page, name).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
});

test('the Rejected tab lists Rejections, by whom, when and why, offering nothing to do', async ({ page, browser }) => {
    const park = await addPark({ name: 'Twice Rejected Park', country: 'GB' });
    const author = await editor(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(author.page, 'irel');
    await author.page.context().close();
    const late = await newcomer(browser);
    await late.page.goto(`/parks/${parkParam(park)}`);
    await changeCountry(late.page, 'fran');
    await late.page.context().close();

    const moderator = await onboardAs(page, 'moderator');
    await page.goto('/review');
    await expect(accountMenuButton(page)).toBeVisible();
    // Opened first, so Rejected was shown before the Rejections
    await chooseTab(page, 'Rejected');
    await expect(rejectedList(page).getByRole('listitem', { name: park.name })).toHaveCount(0);
    await chooseTab(page, 'Pending');
    const pendingEdit = revisionOf(page, park.name);
    await pendingEdit.getByRole('button', { name: 'Reject' }).click();
    await pendingEdit.getByRole('textbox', { name: 'Reason' }).fill('It isn’t in France.');
    await pendingEdit.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(pendingEdit.getByRole('status').filter({ hasText: 'Rejected' })).toBeVisible();
    await chooseTab(page, 'Recent');
    const liveEdit = editsOf(page, park.name);
    await liveEdit.getByRole('button', { name: 'Reject' }).click();
    await liveEdit.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(liveEdit.getByRole('status').filter({ hasText: 'Rejected' })).toBeVisible();

    await chooseTab(page, 'Rejected');
    const items = rejectedList(page).getByRole('listitem', { name: park.name });
    await expect(items).toHaveCount(2);
    // Most recently Rejected first
    await expect(items.nth(0)).toContainText(`Rejected by ${moderator} on ${today()}`);
    await expect(items.nth(0)).toContainText('Accepted, later Rejected');
    await expect(items.nth(0)).not.toContainText('Reason:');
    await expect(items.nth(0).getByRole('region', { name: 'Country' })).toContainText('AfterIreland');
    await expect(items.nth(1)).toContainText(`Rejected by ${moderator} on ${today()}`);
    await expect(items.nth(1)).toContainText('Reason: It isn’t in France.');
    await expect(items.nth(1)).not.toContainText('Accepted, later Rejected');
    await expect(items.nth(1).getByRole('region', { name: 'Country' })).toContainText('ProposedFrance');
    await expect(rejectedList(page).getByRole('button')).toHaveCount(0);
    await expectAccessible(page);
});

test('a Park Deleted by an Admin is on the Rejected tab as Deleted, with its reason and no changes', async ({
    page,
}) => {
    const park = await addPark({ name: 'Deleted Park', country: 'GB' });
    const username = await onboardAs(page, 'admin');
    const reason = `Copyright ${park.id}`;
    await admin(['delete', 'park', park.id, '--as', username, '--reason', reason]);

    await page.goto('/review');
    await expect(accountMenuButton(page)).toBeVisible();
    await chooseTab(page, 'Rejected');
    const deleted = rejectedList(page).getByRole('listitem').filter({ hasText: reason });
    await expect(deleted.getByRole('heading', { level: 2 })).toHaveText('A deleted ParkDeleted');
    await expect(deleted).toContainText(`Rejected by ${username} on ${today()}`);
    await expect(deleted).toContainText(`Reason: ${reason}`);
    await expect(deleted.getByRole('region')).toHaveCount(0);
    // Nothing links to the deleted Park; only usernames link, to their profiles
    await expect(deleted.getByRole('heading', { level: 2 }).getByRole('link')).toHaveCount(0);
    await expectAccessible(page);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 }, hasTouch: true });

        test('the Pending, Recent and Rejected tabs pass axe and never scroll sideways', async ({ page, browser }) => {
            const park = await addPark({
                name: 'Narrow Reviewed Park',
                country: 'GB',
                status_history: [{ status: 'operating', began: '1980' }],
            });
            const author = await newcomer(browser);
            await author.page.goto(`/parks/${parkParam(park)}`);
            await changeCountry(author.page, 'irel');
            await author.page.context().close();

            await onboardAs(page, 'moderator');
            await page.goto('/review');
            await expect(
                page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Review' }),
            ).toBeVisible();
            await expect(revisionOf(page, park.name)).toBeVisible();
            await expectAccessible(page);
            const scrollable = () => page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
            expect(await scrollable()).toBe(false);

            await expect(accountMenuButton(page)).toBeVisible();
            await chooseTab(page, 'Recent');
            await expect(recent(page).getByRole('listitem', { name: park.name }).first()).toBeVisible();
            await expectAccessible(page);
            expect(await scrollable()).toBe(false);

            await chooseTab(page, 'Pending');
            const edit = revisionOf(page, park.name);
            await edit.getByRole('button', { name: 'Reject' }).click();
            await edit.getByRole('textbox', { name: 'Reason' }).fill('Alton Towers is in England, not Ireland.');
            await edit.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
            await expect(edit.getByRole('status').filter({ hasText: 'Rejected' })).toBeVisible();
            await chooseTab(page, 'Rejected');
            await expect(rejectedList(page).getByRole('listitem', { name: park.name })).toBeVisible();
            await expectAccessible(page);
            expect(await scrollable()).toBe(false);
        });
    });
}
