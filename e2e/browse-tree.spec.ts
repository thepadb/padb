import type { Locator, Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import type { ParkResource } from '@/generated/types';
import { expectAccessible, shown } from './expectations';
import { addPark, fixtureSql } from './seed';

// Country branches beside the sheet and in Browse on mobile.

const pageSize = 50;

const tree = (page: Page) => page.getByRole('navigation', { name: 'Browse' });
const country = (scope: Locator) => scope.getByRole('button', { name: 'United Kingdom' });
const parkList = (scope: Locator) => scope.getByRole('list', { name: 'Destinations in United Kingdom' });
const parkLinks = (page: Page) => parkList(tree(page)).getByRole('link');
const highlighted = (page: Page) => tree(page).locator('[aria-current="page"]');
const destinationsApi = (url: URL) => url.pathname === '/browse/destinations';

let beyond: ParkResource;
let irishPark: ParkResource;

test.beforeAll(async () => {
    irishPark = await addPark({ name: 'Tree Park in Ireland', country: 'IE' });
    await Promise.all(
        Array.from({ length: pageSize + 1 }, (_, n) => addPark({ name: `Tree Park ${n}`, country: 'GB' })),
    );
    // Added after a full page of others, so it is never on the first page
    beyond = await addPark({ name: 'Far Tree Park', country: 'GB' });
});

for (const path of ['/', '/parks', '/no-such-page']) {
    test(`shows Countries on ${path} from the server`, async ({ browser }) => {
        // Without JavaScript, only what the server rendered is there
        const context = await browser.newContext({ javaScriptEnabled: false });
        const page = await context.newPage();
        await page.goto(path);
        const countries = tree(page).getByRole('list', { name: 'Countries' });
        await expect(countries.getByText('Ireland', { exact: true })).toBeVisible();
        await expect(countries.getByText('United Kingdom', { exact: true })).toBeVisible();
        await expect(parkLinks(page)).toHaveCount(0);
        await context.close();
    });
}

test('opens Countries by full name and lists only their Parks', async ({ page }) => {
    await page.goto('/');
    const ireland = tree(page).getByRole('button', { name: 'Ireland' });
    await expect(
        tree(page)
            .getByRole('list', { name: 'Countries' })
            .getByRole('button', { name: /^(Ireland|United Kingdom)$/ }),
    ).toHaveText(['Ireland', 'United Kingdom']);
    await expect(ireland).toHaveAttribute('aria-expanded', 'false');
    await ireland.click();
    const irishLinks = tree(page).getByRole('list', { name: 'Destinations in Ireland' }).getByRole('link');
    await expect(irishLinks.filter({ hasText: irishPark.name })).toHaveCount(1);
    await expect(irishLinks.filter({ hasText: 'Tree Park 0' })).toHaveCount(0);
    await country(tree(page)).click();
    await expect(parkLinks(page)).toHaveCount(pageSize);
    await expect(parkLinks(page).filter({ hasText: irishPark.name })).toHaveCount(0);
});

test('"Load more" appends the next page', async ({ page }) => {
    await page.goto('/');
    await country(tree(page)).click();
    await expect(parkLinks(page)).toHaveCount(pageSize);
    const first = await parkLinks(page).allTextContents();
    const nextPage = page.waitForResponse(response => {
        const url = new URL(response.url());
        return url.pathname === '/browse/destinations' && url.searchParams.has('after');
    });
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    expect((await nextPage).ok()).toBe(true);
    await expect(parkLinks(page)).not.toHaveCount(pageSize);
    const after = await parkLinks(page).allTextContents();
    expect(after.slice(0, pageSize)).toEqual(first);
    expect(new Set(after).size).toBe(after.length);
});

test('highlights the Park being viewed, and keeps loaded Parks as you move between them', async ({ page }) => {
    await page.goto('/');
    await country(tree(page)).click();
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    const later = parkLinks(page).nth(pageSize);
    const name = await later.textContent();
    await later.click();
    await expect(page.getByRole('main').getByRole('heading', { level: 1, name: name ?? '' })).toBeVisible();
    await expect(parkLinks(page).nth(pageSize)).toHaveAttribute('aria-current', 'page');
    await expect(highlighted(page)).toHaveCount(1);
});

test('shows and highlights a Park beyond the loaded pages, by ID alone, once', async ({ browser }) => {
    // Rendered by the server, with the rest of the tree
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    await page.goto(`/parks/${beyond.id}`);
    await expect(parkLinks(page)).toHaveCount(pageSize + 1);
    await expect(parkLinks(page).last()).toHaveText(beyond.name);
    await expect(parkLinks(page).last()).toHaveAttribute('aria-current', 'page');
    await context.close();
});

test('keeps a Park beyond the loaded pages once as more load', async ({ page }) => {
    await page.goto(`/parks/${beyond.id}`);
    const loadMore = tree(page).getByRole('button', { name: 'Load more' });
    await loadMore.click();
    await expect(parkLinks(page)).not.toHaveCount(pageSize + 1);
    await expect(tree(page).getByRole('link', { name: beyond.name })).toHaveCount(1);
    await expect(tree(page).getByRole('link', { name: beyond.name })).toHaveAttribute('aria-current', 'page');
});

test('says when Destinations could not be loaded, and tries again', async ({ browserErrors, page }) => {
    await page.goto('/');
    await country(tree(page)).click();
    await expect(parkLinks(page)).toHaveCount(pageSize);
    // Deliberately aborted to exercise the retry.
    await browserErrors.failRoute(page, destinationsApi, 'aborted');
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    await expect(tree(page).getByRole('status')).toHaveText('Destinations could not be loaded.');
    await expect(parkLinks(page)).toHaveCount(pageSize);
    await expectAccessible(page);
    await page.unroute(destinationsApi);
    await tree(page).getByRole('button', { name: 'Try again' }).click();
    await expect(parkLinks(page)).not.toHaveCount(pageSize);
    await expect(tree(page).getByRole('status')).toHaveText(/more Destinations? loaded/);
});

test('can retry loading a Country for the first time', async ({ browserErrors, page }) => {
    await page.goto('/');
    await browserErrors.failRoute(page, destinationsApi, 'aborted');
    await country(tree(page)).click();
    await expect(tree(page).getByRole('status')).toHaveText('Destinations could not be loaded.');
    await page.unroute(destinationsApi);
    await tree(page).getByRole('button', { name: 'Try again' }).click();
    await expect(parkLinks(page)).toHaveCount(pageSize);
});

test('can be used with a keyboard', async ({ page }) => {
    await page.route(
        url => destinationsApi(url) && url.searchParams.has('after'),
        async route => {
            const response = await route.fetch();
            await route.fulfill({ response, json: { ...(await response.json()), next: null } });
        },
        { times: 1 },
    );
    await page.goto('/');
    await expect(country(tree(page))).toBeVisible();
    await country(tree(page)).focus();
    await page.keyboard.press('Space');
    await expect(country(tree(page))).toHaveAttribute('aria-expanded', 'true');
    await expect(parkLinks(page)).toHaveCount(pageSize);
    const loadMore = tree(page).getByRole('button', { name: 'Load more' });
    await loadMore.focus();
    await page.keyboard.press('Enter');
    const link = parkLinks(page).nth(pageSize);
    await expect(loadMore).toBeHidden();
    await expect(link).toBeFocused();
    const name = await link.textContent();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('main').getByRole('heading', { level: 1, name: name ?? '' })).toBeVisible();
});

const dialog = (page: Page) => page.getByRole('dialog', { name: 'Browse' });
const browseLinks = (page: Page) => parkList(dialog(page)).getByRole('link');

async function openBrowse(page: Page) {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Browse' }).click();
}

test('keeps the Parks it has loaded when the screen narrows to Browse', async ({ page }) => {
    await page.goto('/');
    await country(tree(page)).click();
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    await expect(parkLinks(page)).not.toHaveCount(pageSize);
    const loaded = await parkLinks(page).allTextContents();
    await page.setViewportSize({ width: 390, height: 844 });
    await openBrowse(page);
    await expect(browseLinks(page)).toHaveText(loaded);
});

test('keeps the Parks Browse has loaded when the screen widens to the tree', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    await openBrowse(page);
    await country(dialog(page)).click();
    await page.getByRole('dialog', { name: 'Browse' }).getByRole('button', { name: 'Load more' }).click();
    await expect(browseLinks(page)).not.toHaveCount(pageSize);
    const loaded = await browseLinks(page).allTextContents();
    await page.setViewportSize({ width: 1280, height: 720 });
    await expect(parkLinks(page)).toHaveText(loaded);
});

test('moves focus in Browse to the first Park of the last page, as "Load more" goes', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    await openBrowse(page);
    await country(dialog(page)).click();
    const loadMore = page.getByRole('dialog', { name: 'Browse' }).getByRole('button', { name: 'Load more' });
    let shown = pageSize;
    while (true) {
        // biome-ignore lint/performance/noAwaitInLoops: each page follows the one before it
        await loadMore.click();
        await expect(browseLinks(page)).not.toHaveCount(shown);
        if (!(await loadMore.isVisible())) break;
        shown = await browseLinks(page).count();
    }
    await expect(browseLinks(page).nth(shown)).toBeFocused();
});

test('is hidden on narrow screens, leaving the sheet the full width', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    await expect(tree(page)).toBeHidden();
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`passes axe in ${colorScheme}, with a Park highlighted`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await page.goto(`/parks/${beyond.id}`);
        await expect(highlighted(page)).toHaveCount(1);
        await expectAccessible(page);
    });
}

test.describe('Rides in the browse tree', () => {
    let park: ParkResource;
    let ride: string;

    test.beforeAll(async () => {
        park = await addPark({ name: 'Park with Rides', country: 'GB' });
        ride = fixtureSql(
            `WITH created AS (
                INSERT INTO rides (id, park_id, name, category, created_at, updated_at)
                VALUES (uuidv7(), :'park', 'Carousel', 'flat', now(), now()) RETURNING id
             ) SELECT id FROM created;`,
            { park: park.id },
        );
    });

    const contentsOf = (page: Page) => tree(page).getByRole('button', { name: `Contents of ${park.name}` });
    const ridesAt = (page: Page) => tree(page).getByRole('button', { name: `Rides at ${park.name}` });
    const carousel = (page: Page) => tree(page).getByRole('link', { name: 'Carousel' });

    test('opens a Ride on desktop using only the keyboard', async ({ page }) => {
        await page.goto(`/parks/${park.id}`);
        const parkBranch = contentsOf(page);
        await expect(parkBranch).toHaveAttribute('aria-expanded', 'false');
        await expect(carousel(page)).toHaveCount(0);
        await parkBranch.focus();
        await page.keyboard.press('Space');
        await expect(parkBranch).toHaveAttribute('aria-expanded', 'true');
        const branch = ridesAt(page);
        await expect(branch).toHaveAttribute('aria-expanded', 'false');
        await page.keyboard.press('Tab');
        await expect(tree(page).getByRole('link', { name: park.name })).toBeFocused();
        await page.keyboard.press('Tab');
        await expect(branch).toBeFocused();
        await page.keyboard.press('Space');
        await expect(branch).toHaveAttribute('aria-expanded', 'true');
        await expect(carousel(page)).toBeVisible();
        await expectAccessible(page);
        await page.keyboard.press('Tab');
        await expect(carousel(page)).toBeFocused();
        await page.keyboard.press('Enter');
        await expect(page.getByRole('heading', { name: 'Carousel', level: 1 })).toBeVisible();
        await expect(carousel(page)).toHaveAttribute('aria-current', 'page');
        await expect(highlighted(page)).toHaveCount(1);
    });

    test('opens a Ride from Browse on mobile', async ({ page }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        await page.goto(`/parks/${park.id}`);
        await openBrowse(page);
        const dialog = page.getByRole('dialog', { name: 'Browse' });
        await shown(dialog);
        await contentsOf(page).click();
        await ridesAt(page).click();
        await expect(carousel(page)).toBeVisible();
        await expectAccessible(page);
        await carousel(page).click();
        await expect(dialog).toBeHidden();
        await expect(page.getByRole('heading', { name: 'Carousel', level: 1 })).toBeVisible();
        await openBrowse(page);
        await expect(carousel(page)).toHaveAttribute('aria-current', 'page');
    });

    test('keeps an expanded Park when paging reaches it', async ({ page }) => {
        await page.goto(`/parks/${park.id}`);
        const gap = tree(page).getByText('⋯', { exact: true });
        await expect(gap).toBeVisible();
        const parkBranch = contentsOf(page);
        await parkBranch.click();
        const branch = ridesAt(page);
        await branch.click();
        await expect(carousel(page)).toBeVisible();
        const loadMore = tree(page).getByRole('button', { name: 'Load more' });
        while (true) {
            // biome-ignore lint/performance/noAwaitInLoops: each page follows the one before it
            if (!(await gap.isVisible())) break;
            const count = await parkLinks(page).count();
            await loadMore.click();
            await expect
                .poll(async () => !(await gap.isVisible()) || (await parkLinks(page).count()) > count)
                .toBe(true);
        }
        await expect(parkBranch).toHaveAttribute('aria-expanded', 'true');
        await expect(branch).toHaveAttribute('aria-expanded', 'true');
        await expect(carousel(page)).toBeVisible();
    });

    test('renders the current Ride and its Park on a direct visit without JavaScript', async ({ browser }) => {
        const context = await browser.newContext({ javaScriptEnabled: false });
        const page = await context.newPage();
        await page.goto(`/rides/${ride}`);
        await expect(tree(page).getByRole('link', { name: park.name })).toBeVisible();
        await expect(carousel(page)).toHaveAttribute('aria-current', 'page');
        await expect(highlighted(page)).toHaveCount(1);
        await context.close();
    });

    test('does not offer expansion for a Park with no Rides', async ({ page }) => {
        const empty = await addPark({ name: 'Park without Rides', country: 'GB' });
        await page.goto(`/parks/${empty.id}`);
        await expect(tree(page).getByRole('link', { name: empty.name })).toBeVisible();
        await expect(tree(page).getByRole('button', { name: `Rides at ${empty.name}` })).toHaveCount(0);
    });

    test('reports a failed Ride fetch and lets the reader retry', async ({ browserErrors, page }) => {
        const endpoint = (url: URL) => url.pathname === `/browse/parks/${park.id}/rides`;
        await page.goto(`/parks/${park.id}`);
        await browserErrors.failRoute(page, endpoint, 503, { times: 1 });
        await contentsOf(page).click();
        await ridesAt(page).click();
        await expect(tree(page).getByText('Rides could not be loaded.')).toBeVisible();
        await tree(page).getByRole('button', { name: 'Try again' }).click();
        await expect(carousel(page)).toBeVisible();
        await expect(tree(page).getByText('Rides could not be loaded.')).toHaveCount(0);
    });
});

test.describe('Browse tree Shows', () => {
    let park: ParkResource;
    let show: string;

    test.beforeAll(async () => {
        park = await addPark({ name: 'Park with Shows', country: 'GB' });
        show = fixtureSql(
            `WITH created AS (
                INSERT INTO shows (id, park_id, name, created_at, updated_at)
                VALUES (uuidv7(), :'park', 'Stunt Spectacular', now(), now()) RETURNING id
             ) SELECT id FROM created;`,
            { park: park.id },
        );
    });

    const contentsOf = (page: Page) => tree(page).getByRole('button', { name: `Contents of ${park.name}` });
    const showsAt = (page: Page) => tree(page).getByRole('button', { name: `Shows at ${park.name}` });
    const stunt = (page: Page) => tree(page).getByRole('link', { name: 'Stunt Spectacular' });

    test('opens a Show from the browse tree on desktop', async ({ page }) => {
        await page.goto(`/parks/${park.id}`);
        await contentsOf(page).click();
        const branch = showsAt(page);
        await expect(branch).toHaveAttribute('aria-expanded', 'false');
        await expect(stunt(page)).toHaveCount(0);
        await branch.click();
        await expect(branch).toHaveAttribute('aria-expanded', 'true');
        await expect(stunt(page)).toBeVisible();
        await expectAccessible(page);
        await stunt(page).click();
        await expect(page.getByRole('heading', { name: 'Stunt Spectacular', level: 1 })).toBeVisible();
        await expect(stunt(page)).toHaveAttribute('aria-current', 'page');
        await expect(highlighted(page)).toHaveCount(1);
    });

    test('renders the current Show and its Park on a direct visit without JavaScript', async ({ browser }) => {
        const context = await browser.newContext({ javaScriptEnabled: false });
        const page = await context.newPage();
        await page.goto(`/shows/${show}`);
        await expect(tree(page).getByRole('link', { name: park.name })).toBeVisible();
        await expect(stunt(page)).toHaveAttribute('aria-current', 'page');
        await expect(highlighted(page)).toHaveCount(1);
        await context.close();
    });
});
