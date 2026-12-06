import type { Park } from '@padb/api-client';
import type { Locator, Page } from '@playwright/test';
import { expect, test } from './test';
import { expectAccessible } from './expectations';
import { addPark } from './seed';
import { parkParam } from '@/lib/park';

// Phones: below the tree's breakpoint the tree hides, and a bottom nav offers Browse and Parks.

test.use({ viewport: { width: 320, height: 640 }, hasTouch: true });

const bottomNav = (page: Page) => page.getByRole('navigation', { name: 'Main' });
const browseDialog = (page: Page) => page.getByRole('dialog', { name: 'Browse' });

async function openBrowse(page: Page) {
    await bottomNav(page).getByRole('button', { name: 'Browse' }).tap();
    await expect(browseDialog(page)).toBeVisible();
}

let park: Park;

test.beforeAll(async () => {
    park = await addPark({
        name: 'Phone Park with a long name that has to wrap on a narrow screen',
        country: 'GB',
        status_history: [{ status: 'operating', began: '1980' }],
        areas: [{ name: 'Adventureland' }],
    });
});

test('hides the tree, and the bottom nav offers Browse and Parks', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('navigation', { name: 'Browse' })).toBeHidden();
    await expect(bottomNav(page)).toHaveCount(1);
    await expect(bottomNav(page).getByRole('button', { name: 'Browse' })).toBeVisible();
    await bottomNav(page).getByRole('link', { name: 'Parks' }).tap();
    await expect(page).toHaveURL('/parks');
    await expect(page.getByRole('main').getByRole('heading', { level: 1, name: 'Parks' })).toBeVisible();
});

test('Browse opens the tree full-screen', async ({ page }) => {
    await page.goto('/');
    await openBrowse(page);
    const dialog = browseDialog(page);
    await expect(dialog.getByRole('navigation', { name: 'Browse' }).getByRole('list', { name: 'Parks' })).toBeVisible();
    expect(await dialog.boundingBox()).toEqual({ x: 0, y: 0, width: 320, height: 640 });
});

test('Browse closes with Escape, giving focus back', async ({ page }) => {
    await page.goto('/');
    const browse = bottomNav(page).getByRole('button', { name: 'Browse' });
    await openBrowse(page);
    await page.keyboard.press('Escape');
    await expect(browseDialog(page)).toBeHidden();
    await expect(browse).toBeFocused();
});

test('Browse closes by touch', async ({ page }) => {
    await page.goto('/');
    await openBrowse(page);
    await browseDialog(page).getByRole('button', { name: 'Close' }).tap();
    await expect(browseDialog(page)).toBeHidden();
});

test('Browse closes when the screen widens past the tree breakpoint', async ({ page }) => {
    await page.goto('/');
    await openBrowse(page);
    await page.setViewportSize({ width: 1280, height: 720 });
    await expect(browseDialog(page)).toBeHidden();
    await expect(page.getByRole('navigation', { name: 'Browse' })).toBeVisible();
});

test('choosing a Park in Browse opens it and closes Browse', async ({ page }) => {
    await page.goto(`/parks/${park.id}`);
    await openBrowse(page);
    const first = browseDialog(page).getByRole('list', { name: 'Parks' }).getByRole('link').first();
    const name = (await first.textContent()) ?? '';
    await first.tap();
    await expect(browseDialog(page)).toBeHidden();
    await expect(page.getByRole('main').getByRole('heading', { level: 1, name })).toBeVisible();
});

test('choosing the Park being viewed in Browse closes Browse', async ({ page }) => {
    // At the address its link has, so choosing it changes nothing
    await page.goto(`/parks/${parkParam(park)}`);
    await openBrowse(page);
    await browseDialog(page).getByRole('link', { name: park.name }).tap();
    await expect(browseDialog(page)).toBeHidden();
    await expect(page.getByRole('main').getByRole('heading', { level: 1, name: park.name })).toBeVisible();
});

const pages = [
    { name: 'home', path: () => '/' },
    { name: 'Park', path: () => `/parks/${park.id}` },
    { name: 'Parks list', path: () => '/parks' },
    { name: 'Contributor profile', path: () => '/contributors/system' },
    { name: 'not found', path: () => '/no-such-page' },
    { name: 'components', path: () => '/dev/components' },
    { name: 'sign-up', path: () => '/sign-up' },
    { name: 'sign-in', path: () => '/sign-in' },
    { name: 'sign-in link', path: () => '/sign-in-link?error=INVALID_TOKEN' },
    { name: 'forgot password', path: () => '/forgot-password' },
    { name: 'reset password', path: () => '/reset-password?token=not-a-real-token' },
    { name: 'used-up reset link', path: () => '/reset-password?error=INVALID_TOKEN' },
    { name: 'check your email', path: () => '/check-your-email?email=someone@example.com' },
    { name: 'contributor terms', path: () => '/terms' },
];

/** Every link, button and field a person can see under 44px a side; the skip link only shows once focused. */
async function smallTargets(scope: Locator) {
    const all = await scope.getByRole('link').or(scope.getByRole('button')).or(scope.getByRole('combobox')).all();
    const small = await Promise.all(
        all.map(async target => {
            const box = await target.boundingBox();
            const name = await target.textContent();
            const shown = box && name !== 'Skip to content';
            return shown && (box.width < 44 || box.height < 44) ? `${name} ${box.width}x${box.height}` : [];
        }),
    );
    return small.flat();
}

for (const { name, path } of pages) {
    test.describe(`the ${name} page on a phone`, () => {
        test('never scrolls sideways', async ({ page }) => {
            await page.goto(path());
            const overflow = await page.evaluate(() => {
                const root = document.documentElement;
                return root.scrollWidth - root.clientWidth;
            });
            expect(overflow).toBe(0);
        });

        test('has touch targets of at least 44px', async ({ page }) => {
            await page.goto(path());
            expect(await smallTargets(page.locator('body'))).toEqual([]);
        });

        for (const colorScheme of ['light', 'dark'] as const) {
            test(`passes axe in ${colorScheme}`, async ({ page }) => {
                await page.emulateMedia({ colorScheme });
                await page.goto(path());
                await expectAccessible(page);
            });
        }
    });
}

test('the skip link is a 44px touch target once focused', async ({ page }) => {
    await page.goto('/');
    await page.keyboard.press('Tab');
    const box = await page.getByRole('link', { name: 'Skip to content' }).boundingBox();
    expect(box?.height).toBeGreaterThanOrEqual(44);
    expect(box?.width).toBeGreaterThanOrEqual(44);
});

test('the Browse view has touch targets of at least 44px', async ({ page }) => {
    await page.goto('/');
    await openBrowse(page);
    expect(await smallTargets(browseDialog(page))).toEqual([]);
});

for (const colorScheme of ['light', 'dark'] as const) {
    test(`passes axe with Browse open in ${colorScheme}`, async ({ page }) => {
        await page.emulateMedia({ colorScheme });
        await page.goto('/');
        await openBrowse(page);
        await expectAccessible(page);
    });
}
