// A Park's sheet as an onboarded Contributor sees it, for the specs that edit one in place. See docs/agents/design.md
import type { ParkResource as Park } from '@/generated/types';
import type { BrowserContext, Page } from '@playwright/test';
import { expect, test as base } from './browser-errors';
import { password, register, verifyEmail } from './account';
import { parkParam } from '@/lib/park';
import { setReviewFixture } from './seed';

export const sheet = (page: Page) => page.getByRole('main');
export const heading = (page: Page) => sheet(page).getByRole('heading', { level: 1 });
/** A section of the sheet by its title, e.g. "Name History". */
export const section = (page: Page, title: string) =>
    sheet(page).locator('section', { has: page.getByRole('heading', { level: 2, name: new RegExp(`^${title}`) }) });

export const test = base.extend<object, { contributor: Awaited<ReturnType<BrowserContext['storageState']>> }>({
    contributor: [
        async ({ browser }, use, workerInfo) => {
            const context = await browser.newContext({ baseURL: workerInfo.project.use.baseURL });
            const page = await context.newPage();
            const username = `Editor-${crypto.randomUUID().slice(0, 8)}`;
            try {
                await verifyEmail(page, await register(page, `${username}@example.test`));
                await page.getByLabel('Username').fill(username);
                await page.getByLabel('New password').fill(password);
                await page.getByRole('checkbox', { name: 'I accept the contributor terms' }).check();
                await page.getByRole('button', { name: 'Finish onboarding' }).click();
                await expect(
                    page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'New Park' }),
                ).toBeVisible();
                setReviewFixture(username, 'contributor', true);
                await use(await context.storageState());
            } finally {
                await context.close();
            }
        },
        { scope: 'worker' },
    ],
    storageState: async ({ contributor }, use) => use(contributor),
});

/** Opens `park`'s page as someone onboarded once its pencils show. */
export async function editing(page: Page, park: Park) {
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('button', { name: 'Edit name', exact: true })).toBeVisible();
}
