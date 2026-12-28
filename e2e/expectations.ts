import AxeBuilder from '@axe-core/playwright';
import type { Locator, Page } from '@playwright/test';
import { expect } from '@playwright/test';

// The accessibility bar: WCAG 2.2 AA, which includes every A and AA rule from 2.0 and 2.1.
const wcag22aa = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22a', 'wcag22aa'];

/** Fails on any WCAG 2.2 AA violation axe finds on the page as it stands, or only within `include`'s selector. */
export async function expectAccessible(page: Page, include?: string) {
    await page.evaluate(async () => {
        const paint = () =>
            new Promise<void>(resolve => {
                requestAnimationFrame(() => {
                    requestAnimationFrame(() => resolve());
                });
            });
        await paint();
        const finiteAnimations = document
            .getAnimations()
            .filter(animation => Number.isFinite(animation.effect?.getComputedTiming().endTime));
        await Promise.allSettled(finiteAnimations.map(animation => animation.finished));
        await paint();
    });
    const axe = new AxeBuilder({ page }).withTags(wcag22aa);
    const { violations } = await (include ? axe.include(include) : axe).analyze();
    expect(violations.map(({ id, help, nodes }) => ({ id, help, targets: nodes.map(node => node.target) }))).toEqual(
        [],
    );
}

/** Waits for `popup` to finish opening, so axe doesn't measure contrast while it is still fading in. */
export async function shown(popup: Locator) {
    await expect(popup).toBeVisible();
    await expect(popup).toHaveCSS('opacity', '1');
    await popup.evaluate(element => Promise.all(element.getAnimations().map(animation => animation.finished)));
}

/** The shell every page sits in: header with wordmark and nav, the browse tree, the sheet, and the footer's source link. */
export async function expectShell(page: Page) {
    const header = page.getByRole('banner');
    await expect(header.getByRole('link', { name: 'PADB' })).toHaveAttribute('href', '/');
    await expect(header.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Parks' })).toBeVisible();
    await expect(page.getByRole('navigation', { name: 'Browse' })).toBeVisible();
    await expect(page.getByRole('main')).toBeVisible();
    await expect(page.getByRole('contentinfo').getByRole('link', { name: /^Source/ })).toHaveAttribute(
        'href',
        /^https:\/\/github\.com\/thepadb\/padb/,
    );
}
