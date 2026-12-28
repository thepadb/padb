import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import type { ParkResource } from '@/generated/types';
import { expectAccessible } from './expectations';
import { addPark } from './seed';

// The browse tree beside the sheet: first page server-rendered, "Load more" over cursors, and Browse on mobile.

const pageSize = 50;

const tree = (page: Page) => page.getByRole('navigation', { name: 'Browse' });
const parkLinks = (page: Page) => tree(page).getByRole('list', { name: 'Parks' }).getByRole('link');
const highlighted = (page: Page) => tree(page).locator('[aria-current="page"]');
const parksApi = (url: URL) => url.pathname === '/api/v1/parks';

let beyond: ParkResource;

test.beforeAll(async () => {
    await Promise.all(
        Array.from({ length: pageSize + 1 }, (_, n) => addPark({ name: `Tree Park ${n}`, country: 'GB' })),
    );
    // Added after a full page of others, so it is never on the first page
    beyond = await addPark({ name: 'Far Tree Park', country: 'GB' });
});

for (const path of ['/', '/parks', '/no-such-page']) {
    test(`shows on ${path} with the first page of Parks from the server`, async ({ browser }) => {
        // Without JavaScript, only what the server rendered is there
        const context = await browser.newContext({ javaScriptEnabled: false });
        const page = await context.newPage();
        await page.goto(path);
        await expect(parkLinks(page)).toHaveCount(pageSize);
        await context.close();
    });
}

test('"Load more" appends the next page', async ({ page }) => {
    await page.goto('/');
    const first = await parkLinks(page).allTextContents();
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    await expect(parkLinks(page)).not.toHaveCount(pageSize);
    const after = await parkLinks(page).allTextContents();
    expect(after.slice(0, pageSize)).toEqual(first);
    expect(new Set(after).size).toBe(after.length);
});

test('highlights the Park being viewed, and keeps loaded Parks as you move between them', async ({ page }) => {
    await page.goto('/');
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

test('says when Parks could not be loaded, and tries again', async ({ browserErrors, page }) => {
    await page.goto('/');
    // Deliberately aborted to exercise the retry.
    await browserErrors.failRoute(page, parksApi, 'aborted');
    await tree(page).getByRole('button', { name: 'Load more' }).click();
    await expect(tree(page).getByRole('status')).toHaveText('Parks could not be loaded.');
    await expect(parkLinks(page)).toHaveCount(pageSize);
    await expectAccessible(page);
    await page.unroute(parksApi);
    await tree(page).getByRole('button', { name: 'Try again' }).click();
    await expect(parkLinks(page)).not.toHaveCount(pageSize);
    await expect(tree(page).getByRole('status')).toHaveText(/more Parks? loaded/);
});

test('can be used with a keyboard', async ({ page }) => {
    await page.route(
        url => parksApi(url) && url.searchParams.has('after'),
        async route => {
            const response = await route.fetch();
            await route.fulfill({ response, json: { ...(await response.json()), next: null } });
        },
        { times: 1 },
    );
    await page.goto('/');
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

const browseLinks = (page: Page) =>
    page.getByRole('dialog', { name: 'Browse' }).getByRole('list', { name: 'Parks' }).getByRole('link');

async function openBrowse(page: Page) {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Browse' }).click();
}

test('keeps the Parks it has loaded when the screen narrows to Browse', async ({ page }) => {
    await page.goto('/');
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
