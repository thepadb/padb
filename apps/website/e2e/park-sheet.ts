// A Park's sheet as an onboarded Contributor sees it, for the specs that edit one in place. See docs/agents/design.md
import type { Park } from '@padb/api-client';
import type { Page } from '@playwright/test';
import { onboardPastReview } from './accounts';
import { newEmail } from './mail';
import { expect } from './test';
import { parkParam } from '@/lib/park';

export const sheet = (page: Page) => page.getByRole('main');
export const heading = (page: Page) => sheet(page).getByRole('heading', { level: 1 });
/** A section of the sheet by its title, e.g. "Name History". */
export const section = (page: Page, title: string) =>
    sheet(page).locator('section', { has: page.getByRole('heading', { level: 2, name: new RegExp(`^${title}`) }) });

/** Opens `park`'s page as someone onboarded and past review, so their saves go live, once its pencils show. */
export async function editing(page: Page, park: Park) {
    await onboardPastReview(page, newEmail());
    await page.goto(`/parks/${parkParam(park)}`);
    await expect(sheet(page).getByRole('button', { name: 'Edit name', exact: true })).toBeVisible();
}
