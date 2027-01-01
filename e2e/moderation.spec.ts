import type { Browser, Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { expectAccessible, expectShell } from './expectations';
import { section, sheet } from './park-sheet';
import { addPark, fixtureSql, moderate, setReviewFixture } from './seed';
import { parkParam } from '@/lib/park';

// Bans, roles, Promote and Demote: from the command line, or by a Moderator or Admin from a profile, which only they
// see, and from the review page. See ADR 0013 and docs/agents/design.md

type Role = 'contributor' | 'trusted_contributor' | 'moderator' | 'admin';

/** Today, as the site words a day. */
const today = () =>
    new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** Who this worker's current test onboarded */
const onboarded: Array<string> = [];

/** Signs `page` in as a new onboarded Contributor, past review unless `inReview`, with `role` if given. */
async function onboard(
    page: Page,
    { role = 'contributor', inReview = false }: { role?: Role; inReview?: boolean } = {},
) {
    const username = `Mod-${crypto.randomUUID().slice(0, 8)}`;
    onboarded.push(username);
    const email = `${username.toLowerCase()}@example.test`;
    const password = 'a different test password';
    fixtureSql(
        `INSERT INTO users (public_id, name, email, email_verified_at, username, password, terms_version,
                            terms_accepted_at, joined_at, created_at, updated_at)
         VALUES (uuidv7(), '', :'email', now(), :'username', :'password_hash', '2026-12-01', now(), now(), now(), now());`,
        { email, username, password_hash: '$2y$12$abcdefghijklmnopqrstuuHckPXH/4xKEGzqViUZGE/fbtrl3x2pG' },
    );
    await page.goto('/sign-in');
    const signIn = sheet(page).getByRole('form', { name: 'Sign in' });
    await signIn.getByLabel('Email address').fill(email);
    await signIn.getByLabel('Password', { exact: true }).fill(password);
    await signIn.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL('/');
    setReviewFixture(username, role, !inReview);
    return username;
}

/** A page in a browser of its own, signed in as a new Contributor. */
async function signedIn(browser: Browser, options?: { role?: Role; inReview?: boolean }) {
    const context = await browser.newContext({ baseURL: test.info().project.use.baseURL });
    const page = await context.newPage();
    return { page, username: await onboard(page, options) };
}

/** A new Contributor, signed in elsewhere and then left, returning their username. */
async function someone(browser: Browser, options?: { role?: Role; inReview?: boolean }) {
    const { page, username } = await signedIn(browser, options);
    await page.context().close();
    return username;
}

// Withdraws what each test's own Contributors left Pending, so Review's first page stays free for the other specs,
// leaving alone those of tests still running in other workers
test.afterEach(() => {
    fixtureSql(
        `UPDATE revisions SET rejected_by = contributor_id, rejected_at = clock_timestamp(), kept_fields = '[]'::jsonb
         WHERE state = 'pending'
           AND contributor_id IN (SELECT id FROM users WHERE username = ANY (string_to_array(:'usernames', ',')));`,
        { usernames: onboarded.splice(0).join(',') },
    );
});

const moderation = (page: Page) => section(page, 'Moderation');
const roleSelect = (page: Page) => moderation(page).getByRole('combobox', { name: 'Role' });

/** Opens `username`'s profile once it has hydrated, so any button would show by now. */
async function openProfile(page: Page, username: string, signedInToo = true) {
    await page.goto(`/contributors/${username}`);
    await expect(sheet(page).getByRole('heading', { level: 1, name: username })).toBeVisible();
    if (signedInToo) await expect(page.getByText(/^Signed in as /)).toBeAttached();
}

/** Opens the country editor of the sheet and picks the first country matching `typed`, ready to save. */
async function startChangingCountry(page: Page, typed: string) {
    await sheet(page).getByRole('button', { name: 'Edit country' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the country' });
    await form.getByRole('combobox', { name: 'New country' }).fill(typed);
    await page.getByRole('listbox').getByRole('option').first().click();
    return form;
}

async function countryOf(page: Page, park: string) {
    return ((await (await page.request.get(`/api/v1/parks/${park}`)).json()) as { country: string }).country;
}

async function choose(page: Page, role: string) {
    await roleSelect(page).click();
    await page.getByRole('listbox').getByRole('option', { name: role, exact: true }).click();
}

test('a Contributor banned while signed in is told so when they save, and saves again once unbanned', async ({
    page,
}) => {
    const park = await addPark({ name: 'Banned Park', country: 'GB-ENG' });
    const username = await onboard(page);
    moderate(['ban', username]);
    await page.goto(`/parks/${parkParam(park)}`);

    const form = await startChangingCountry(page, 'irel');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('alert')).toHaveText('Your account is banned from editing.');

    moderate(['unban', username]);
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('IE');
});

test('a Moderator bans from a profile, after confirming, refusing the next save, then unbans', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Moderated Park', country: 'GB-ENG' });
    const target = await signedIn(browser);
    await target.page.goto(`/parks/${parkParam(park)}`);
    const form = await startChangingCountry(target.page, 'irel');

    const moderator = await onboard(page, { role: 'moderator' });
    await openProfile(page, target.username);
    await expect(moderation(page)).toContainText('Not banned.');

    // Cancel bans no one, and gives focus back
    const ban = moderation(page).getByRole('button', { name: `Ban ${target.username}`, exact: true });
    await ban.click();
    const dialog = page.getByRole('alertdialog', { name: `Ban ${target.username}?` });
    await expect(dialog).toContainText('every save of theirs is refused');
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(ban).toBeFocused();
    await expect(moderation(page)).toContainText('Not banned.');

    await ban.click();
    await dialog.getByRole('button', { name: 'Ban', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status').first()).toHaveText(
        `${target.username} is banned. Their next save will be refused.`,
    );
    await expect(moderation(page)).toContainText(`Banned on ${today()} by ${moderator}.`);
    await expect(moderation(page).getByRole('link', { name: moderator })).toHaveAttribute(
        'href',
        `/contributors/${moderator}`,
    );
    await expect(ban).toBeHidden();
    await expectShell(page);
    await expectAccessible(page);

    // Their next save is refused, with no new sign-in
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('alert')).toHaveText('Your account is banned from editing.');

    await moderation(page)
        .getByRole('button', { name: `Unban ${target.username}` })
        .click();
    await expect(moderation(page).getByRole('status').first()).toHaveText(
        `${target.username} is no longer banned. Their next save will succeed.`,
    );
    await expect(moderation(page)).toContainText('Not banned.');
    await expect(ban).toBeVisible();

    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('IE');
    await target.page.context().close();
});

test('a Moderator finds a reported API key by its prefix, blocks it after confirming, and unblocks it', async ({
    page,
    browser,
}) => {
    const owner = await signedIn(browser);
    await owner.page.goto('/settings/api-keys');
    await owner.page.getByLabel('Name', { exact: true }).fill('Queue times app');
    await owner.page.getByRole('button', { name: 'Create key' }).click();
    const key = await owner.page.getByRole('textbox', { name: 'Your new API key' }).inputValue();
    const prefix = key.slice(0, 12);
    const status = async () =>
        (await owner.page.request.get('/api/v1/health', { headers: { Authorization: `Bearer ${key}` } })).status();

    await onboard(page, { role: 'moderator' });
    await openProfile(page, owner.username);
    const keys = moderation(page).getByRole('list', { name: `${owner.username}’s API keys` });
    await expect(keys).toContainText(`${prefix}…`);
    const block = page.getByRole('button', { name: `Block Queue times app (${prefix})`, exact: true });
    const unblock = page.getByRole('button', { name: `Unblock Queue times app (${prefix})`, exact: true });
    await expect(block).toBeVisible();
    await expectAccessible(page);

    await moderation(page).getByRole('link', { name: 'Find an API key by its prefix' }).click();
    await expect(page).toHaveURL('/moderation/api-keys');
    await expectShell(page);
    await expectAccessible(page);
    const field = page.getByLabel('Key prefix');
    await field.fill('padb_nothing');
    await page.getByRole('button', { name: 'Find key' }).click();
    await expect(page.getByRole('status').filter({ hasText: 'No API key' })).toHaveText(
        'No API key has the prefix padb_nothing.',
    );
    await field.fill(`  ${key}`);
    await expect(field).toHaveValue(prefix);
    await field.press('Enter');
    const matches = page.getByRole('list', { name: 'Matching API keys' });
    await expect(matches.getByRole('link', { name: owner.username })).toBeVisible();

    const dialog = page.getByRole('alertdialog', { name: 'Block Queue times app?' });
    await block.click();
    await expect(dialog).toContainText('Every request to the public API with this key is refused');
    await expectAccessible(page);
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(block).toBeFocused();
    expect(await status()).toBe(200);

    await block.click();
    await dialog.getByRole('button', { name: 'Block key' }).click();
    await expect(dialog).toBeHidden();
    await expect(unblock).toBeFocused();
    await expect(page.getByText('Queue times app is blocked. Requests with it are now refused.')).toBeVisible();
    await expect(matches).toContainText('Blocked');
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expectAccessible(page);
    await page.setViewportSize({ width: 320, height: 640 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    expect(await status()).toBe(401);

    await owner.page.reload();
    await expect(owner.page.getByRole('list', { name: 'Your API keys' })).toContainText(
        'Blocked. Requests with this key are refused.',
    );
    await expectAccessible(owner.page);

    await openProfile(page, owner.username);
    await unblock.click();
    await expect(block).toBeFocused();
    await expect(page.getByText('Queue times app is no longer blocked.')).toBeVisible();
    await expect(keys).not.toContainText('Blocked');
    expect(await status()).toBe(200);
    await owner.page.context().close();
});

test('a reader and a plain Contributor see no moderation and no controls', async ({ page, browser }) => {
    const target = await someone(browser, { inReview: true });
    moderate(['ban', target]);
    moderate(['set-role', target, 'trusted_contributor']);

    await openProfile(page, target, false);
    await expect(moderation(page)).toHaveCount(0);
    await expect(sheet(page)).not.toContainText('Banned');
    await expect(sheet(page)).not.toContainText('Role changed');
    await expect(sheet(page).getByRole('button', { name: /ban|promote|demote/i })).toHaveCount(0);

    for (const role of ['contributor', 'trusted_contributor'] as const) {
        // biome-ignore lint/performance/noAwaitInLoops: one signed-in browser at a time
        const viewer = await signedIn(browser, { role });
        await openProfile(viewer.page, target);
        await expect(moderation(viewer.page)).toHaveCount(0);
        await expect(sheet(viewer.page)).not.toContainText('Banned');
        await expect(sheet(viewer.page).getByRole('button', { name: /ban|promote|demote/i })).toHaveCount(0);
        await viewer.page.context().close();
    }
});

test('a Moderator sees an Admin’s ban but can’t change it, nor their own; an Admin bans a Moderator', async ({
    page,
    browser,
}) => {
    const banned = await someone(browser, { role: 'admin' });
    moderate(['ban', banned]);
    const moderator = await signedIn(browser, { role: 'moderator' });

    await openProfile(moderator.page, banned);
    // From the command line, so by the system Contributor
    await expect(moderation(moderator.page)).toContainText(`Banned on ${today()} by system.`);
    await expect(moderation(moderator.page).getByRole('button', { name: /ban/i })).toHaveCount(0);

    await openProfile(moderator.page, moderator.username);
    await expect(moderation(moderator.page)).toContainText('Not banned.');
    await expect(moderation(moderator.page).getByRole('button')).toHaveCount(0);

    const admin = await onboard(page, { role: 'admin' });
    await openProfile(page, moderator.username);
    await moderation(page)
        .getByRole('button', { name: `Ban ${moderator.username}`, exact: true })
        .click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Ban', exact: true }).click();
    await expect(moderation(page)).toContainText(`Banned on ${today()} by ${admin}.`);

    // Banned, they moderate no more, from their next request
    await openProfile(moderator.page, banned);
    await expect(moderation(moderator.page)).toHaveCount(0);
    await moderator.page.context().close();
});

test('an Admin makes a Contributor a Moderator, who moderates from their next request, then back again', async ({
    page,
    browser,
}) => {
    const target = await signedIn(browser);
    const other = await someone(browser);
    const admin = await onboard(page, { role: 'admin' });

    await openProfile(target.page, other);
    await expect(moderation(target.page)).toHaveCount(0);

    await openProfile(page, target.username);
    await expect(roleSelect(page)).toHaveText('Contributor');
    // Raising needs no confirming
    await choose(page, 'Moderator');
    await expect(page.getByRole('alertdialog')).toHaveCount(0);
    await expect(moderation(page).getByRole('status').filter({ hasText: 'is now' })).toHaveText(
        `${target.username} is now a Moderator. It takes effect from their next request.`,
    );
    await expect(roleSelect(page)).toHaveText('Moderator');
    await expect(moderation(page)).toContainText(`Role changed on ${today()} by ${admin}.`);
    await expect(moderation(page).getByRole('link', { name: admin })).toHaveAttribute('href', `/contributors/${admin}`);
    await expectShell(page);
    await expectAccessible(page);

    // With no new sign-in
    await openProfile(target.page, other);
    await expect(moderation(target.page)).toContainText('Not banned.');
    await expect(moderation(target.page).getByRole('button', { name: `Ban ${other}`, exact: true })).toBeVisible();

    // Lowering asks first; Cancel changes nothing, and gives focus back
    await choose(page, 'Contributor');
    const dialog = page.getByRole('alertdialog', { name: `Make ${target.username} a Contributor?` });
    await expect(dialog).toContainText(
        'They can no longer Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts, from their next request.',
    );
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(roleSelect(page)).toBeFocused();
    await expect(roleSelect(page)).toHaveText('Moderator');
    await page.reload();
    await expect(roleSelect(page)).toHaveText('Moderator');

    await choose(page, 'Contributor');
    await dialog.getByRole('button', { name: 'Lower role' }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status').filter({ hasText: 'is now' })).toHaveText(
        `${target.username} is now a Contributor. It takes effect from their next request.`,
    );
    await expect(roleSelect(page)).toHaveText('Contributor');
    await expect(roleSelect(page)).toBeFocused();

    await openProfile(target.page, other);
    await expect(moderation(target.page)).toHaveCount(0);
    await target.page.context().close();
});

test('a Moderator grants and takes away Trusted Contributor, but no one can change their own role', async ({
    page,
    browser,
}) => {
    const target = await someone(browser);
    moderate(['set-role', target, 'trusted_contributor']);
    const moderator = await signedIn(browser, { role: 'moderator' });
    await openProfile(moderator.page, target);
    await expect(moderation(moderator.page)).toContainText(`Role changed on ${today()} by system.`);
    await roleSelect(moderator.page).click();
    const options = moderator.page.getByRole('listbox').getByRole('option');
    await expect(options).toHaveText(['Contributor', 'Trusted Contributor']);
    await options.getByText('Contributor', { exact: true }).click();
    await moderator.page.getByRole('alertdialog').getByRole('button', { name: 'Lower role' }).click();
    await expect(roleSelect(moderator.page)).toHaveText('Contributor');
    await choose(moderator.page, 'Trusted Contributor');
    await expect(roleSelect(moderator.page)).toHaveText('Trusted Contributor');
    await openProfile(moderator.page, moderator.username);
    await expect(roleSelect(moderator.page)).toHaveCount(0);
    await moderator.page.context().close();

    const admin = await onboard(page, { role: 'admin' });
    await openProfile(page, admin);
    await expect(moderation(page)).toContainText('Not banned.');
    await expect(moderation(page).getByRole('combobox')).toHaveCount(0);
});

test('a Moderator promotes a Contributor from their profile, whose next save goes live, then Demotes them', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Standing Park', country: 'GB-ENG' });
    const author = await signedIn(browser, { inReview: true });
    await author.page.goto(`/parks/${parkParam(park)}`);
    const pending = await startChangingCountry(author.page, 'fran');
    await pending.getByRole('button', { name: 'Save' }).click();
    await expect(pending).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('GB-ENG');
    await onboard(page, { role: 'moderator' });

    await openProfile(page, author.username);
    await expect(moderation(page)).toContainText('In review. Their saves are Pending until they pass.');
    await expect(moderation(page).getByRole('button', { name: /^Demote/ })).toHaveCount(0);
    await moderation(page)
        .getByRole('button', { name: `Promote ${author.username}` })
        .click();
    await expect(moderation(page).getByRole('status').filter({ hasText: 'passed review' })).toHaveText(
        `${author.username} has passed review. Their next save goes live; any Pending Revisions stay Pending.`,
    );
    await expect(moderation(page)).toContainText('Passed review. Their saves go live.');
    await expect(moderation(page).getByRole('button', { name: /^Promote/ })).toHaveCount(0);
    await expectAccessible(page);

    // Their Pending edit stays Pending, but the next goes live
    expect(await countryOf(page, park.id)).toBe('GB-ENG');
    await author.page.reload();
    const live = await startChangingCountry(author.page, 'irel');
    await live.getByRole('button', { name: 'Save' }).click();
    await expect(live).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('IE');

    // Demote asks first; Cancel changes nothing, and gives focus back
    const demote = moderation(page).getByRole('button', { name: `Demote ${author.username}` });
    await demote.click();
    const dialog = page.getByRole('alertdialog', { name: `Demote ${author.username}?` });
    await expect(dialog).toContainText('Their saves are Pending from their next one');
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(dialog).toBeHidden();
    await expect(demote).toBeFocused();

    await demote.click();
    await dialog.getByRole('button', { name: 'Demote', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(moderation(page).getByRole('status').filter({ hasText: 'Demoted' })).toHaveText(
        `${author.username} is demoted. Their next save will be Pending.`,
    );
    await expect(moderation(page)).toContainText('In review. Their saves are Pending until they pass.');
    await expect(moderation(page).getByRole('button', { name: `Promote ${author.username}` })).toBeVisible();

    await author.page.reload();
    const next = await startChangingCountry(author.page, 'germ');
    await next.getByRole('button', { name: 'Save' }).click();
    await expect(next).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('IE');
    await author.page.context().close();
});

test('a Moderator promotes from Pending and Demotes from Recent, but never on their own Revision', async ({
    page,
    browser,
}) => {
    const theirs = await addPark({ name: 'Their Review Park', country: 'GB-ENG' });
    const mine = await addPark({ name: 'My Review Park', country: 'GB-ENG' });
    const author = await signedIn(browser, { inReview: true });
    await author.page.goto(`/parks/${parkParam(theirs)}`);
    const form = await startChangingCountry(author.page, 'fran');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();

    await onboard(page, { role: 'moderator', inReview: true });
    await page.goto(`/parks/${parkParam(mine)}`);
    const own = await startChangingCountry(page, 'spa');
    await own.getByRole('button', { name: 'Save' }).click();
    await expect(own).toBeHidden();

    await page.goto('/review');
    const card = (name: string) => sheet(page).getByRole('listitem', { name, exact: true });
    await expect(card(mine.name)).toBeVisible();
    await expect(card(mine.name).getByRole('button', { name: /^(Promote|Demote)/ })).toHaveCount(0);
    await card(theirs.name)
        .getByRole('button', { name: `Promote ${author.username}` })
        .click();
    await expect(card(theirs.name).getByRole('status').filter({ hasText: 'passed review' })).toHaveText(
        `${author.username} has passed review. Their next save goes live; any Pending Revisions stay Pending.`,
    );
    await expect(card(theirs.name).getByRole('button', { name: 'Accept', exact: true })).toBeVisible();
    await card(theirs.name).getByRole('button', { name: 'Accept', exact: true }).click();
    await expect(card(theirs.name)).toHaveCount(0);

    await sheet(page).getByRole('tab', { name: 'Recent' }).click();
    const recent = card(theirs.name);
    await expect(recent).toBeVisible();
    await expect(recent.getByRole('button', { name: /^Promote/ })).toHaveCount(0);
    await recent.getByRole('button', { name: `Demote ${author.username}` }).click();
    const dialog = page.getByRole('alertdialog', { name: `Demote ${author.username}?` });
    await dialog.getByRole('button', { name: 'Demote', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(recent.getByRole('status').filter({ hasText: 'Demoted' })).toHaveText(
        `${author.username} is demoted. Their next save will be Pending.`,
    );
    await expectAccessible(page);

    await author.page.reload();
    const next = await startChangingCountry(author.page, 'irel');
    await next.getByRole('button', { name: 'Save' }).click();
    await expect(next).toBeHidden();
    expect(await countryOf(page, theirs.id)).toBe('FR');
    await author.page.context().close();
});

test('a Moderator Rejects then Demotes a Contributor from Recent, so their next save is Pending', async ({
    page,
    browser,
}) => {
    const park = await addPark({ name: 'Demoted Park', country: 'GB-ENG' });
    const author = await signedIn(browser);
    await author.page.goto(`/parks/${parkParam(park)}`);
    const form = await startChangingCountry(author.page, 'irel');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('IE');

    await onboard(page, { role: 'moderator' });
    await page.goto('/review?tab=recent');
    const revision = sheet(page).getByRole('listitem', { name: park.name, exact: true });
    const demote = revision.getByRole('button', { name: `Demote ${author.username}` });
    // Beside Reject, and still there once it's Rejected, as a bad edit is often why
    await revision.getByRole('button', { name: 'Reject' }).click();
    await revision.getByRole('form', { name: 'Reject' }).getByRole('button', { name: 'Reject' }).click();
    await expect(revision.getByRole('status').filter({ hasText: 'Rejected.' })).toBeVisible();
    await expect(revision).toBeFocused();
    expect(await countryOf(page, park.id)).toBe('GB-ENG');
    await demote.click();
    const dialog = page.getByRole('alertdialog', { name: `Demote ${author.username}?` });
    await dialog.getByRole('button', { name: 'Demote', exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(revision.getByRole('status').filter({ hasText: 'Demoted' })).toHaveText(
        `${author.username} is demoted. Their next save will be Pending.`,
    );
    await expect(demote).toHaveCount(0);
    await expectAccessible(page);

    // Their next save is Pending, and Pending offers Promote for them again
    await author.page.reload();
    const next = await startChangingCountry(author.page, 'fran');
    await next.getByRole('button', { name: 'Save' }).click();
    await expect(next).toBeHidden();
    expect(await countryOf(page, park.id)).toBe('GB-ENG');
    await author.page.context().close();
    await page.goto('/review');
    await expect(
        sheet(page)
            .getByRole('listitem', { name: park.name, exact: true })
            .getByRole('button', { name: `Promote ${author.username}` }),
    ).toBeVisible();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test.describe(`in ${colorScheme}`, () => {
        test.use({ colorScheme, viewport: { width: 320, height: 800 } });

        test('a profile’s Moderation and its Ban, lowering and Demote dialogs pass axe', async ({ page, browser }) => {
            const target = await someone(browser, { role: 'moderator' });
            await onboard(page, { role: 'admin' });
            await openProfile(page, target);
            await expectAccessible(page);
            const settle = async (name: string) => {
                const dialog = page.getByRole('alertdialog', { name });
                await expect(dialog).toBeVisible();
                await dialog.evaluate(element =>
                    Promise.all(element.getAnimations().map(animation => animation.finished)),
                );
                await page.mouse.move(0, 0);
                await expectAccessible(page);
                await dialog.getByRole('button', { name: 'Cancel' }).click();
                await expect(dialog).toBeHidden();
            };
            await moderation(page)
                .getByRole('button', { name: `Ban ${target}`, exact: true })
                .click();
            await settle(`Ban ${target}?`);
            await choose(page, 'Contributor');
            await settle(`Make ${target} a Contributor?`);
            await moderation(page)
                .getByRole('button', { name: `Demote ${target}` })
                .click();
            await settle(`Demote ${target}?`);
            const width = await page.evaluate(() => document.documentElement.scrollWidth);
            expect(width).toBeLessThanOrEqual(320);
        });
    });
}
