import { expect, test } from './browser-errors';

// The browser errors fixture itself: these fail by design, so a fixture that stops failing them fails here.

test.fail('a console error fails the test', async ({ page }) => {
    await page.goto('/');
    await page.evaluate(() => console.error('A deliberate console error'));
});

test.fail('an uncaught page error fails the test', async ({ page }) => {
    await page.goto('/');
    await Promise.all([
        page.waitForEvent('pageerror'),
        page.evaluate(() => {
            setTimeout(() => {
                throw new Error('A deliberate page error');
            });
        }),
    ]);
});

test.fail('an allowed error that never comes fails the test', async ({ browserErrors, page }) => {
    browserErrors.allow('/api/v1/parks', 503);
    await page.goto('/');
});

test('an allowed error passes', async ({ browserErrors, page }) => {
    await page.goto('/');
    await browserErrors.failRoute(page, '**/api/v1/parks', 503);
    const status = await page.evaluate(async () => (await fetch('/api/v1/parks')).status);
    expect(status).toBe(503);
});
