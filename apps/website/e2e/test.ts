import { expect, test as base } from '@playwright/test';

export { expect };

/**
 * Playwright's `test`, failing any test whose page hydrates differently from how the server rendered it, which
 * React only logs, e.g. text from data that differs between Node and the browser.
 */
export const test = base.extend<{ sameOnServerAndBrowser: undefined }>({
    sameOnServerAndBrowser: [
        async ({ page }, use) => {
            const mismatches: Array<string> = [];
            // Production builds give React's error codes instead: 418, 419, 423 and 425 are hydration's
            const recordIfMismatch = (text: string) => {
                if (/hydrat|React error #4(18|19|23|25)\b/i.test(text)) mismatches.push(text.split('\n')[0]);
            };
            page.on('console', message => {
                if (message.type() === 'error') recordIfMismatch(message.text());
            });
            page.on('pageerror', error => recordIfMismatch(error.message));
            await use(undefined);
            expect(mismatches, 'the page hydrated differently from how the server rendered it').toEqual([]);
        },
        { auto: true },
    ],
});
