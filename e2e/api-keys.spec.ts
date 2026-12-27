import type { Page } from '@playwright/test';
import { expect, test } from './browser-errors';
import { signInContributor } from './contributor-fixture';
import { expectAccessible, expectShell } from './expectations';

// Moves off the button just clicked and lets it fade back, so axe measures it at rest
async function rest(page: Page) {
    await page.mouse.move(0, 0);
    await page.evaluate(() => Promise.all(document.getAnimations().map(animation => animation.finished)));
}

test('a signed-out reader is sent to sign in', async ({ page }) => {
    await page.goto('/settings/api-keys');
    await expect(page).toHaveURL('/sign-in?redirect=%2Fsettings%2Fapi-keys');
});

test('API keys can be created, shown once, listed, capped and revoked', async ({ browserErrors, context, page }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await signInContributor(page);
    await page.goto('/settings');
    await page.getByRole('link', { name: 'Manage API keys' }).click();
    await expect(page).toHaveURL('/settings/api-keys');
    await expectShell(page);
    await expect(page.getByRole('heading', { level: 1, name: 'API keys' })).toBeVisible();
    await expect(page.getByText('No API keys yet.')).toBeVisible();
    await expectAccessible(page);

    const name = page.getByLabel('Name', { exact: true });
    const create = page.getByRole('button', { name: 'Create key' });
    const list = page.getByRole('list', { name: 'Your API keys' });
    const secret = page.getByRole('textbox', { name: 'Your new API key' });

    browserErrors.allow('/settings/api-keys', 422);
    await create.click();
    await expect(page.getByRole('alert')).toHaveText('Enter a name for the key.');

    await name.fill('Queue times app');
    await create.click();
    await expect(secret).toHaveValue(/^padb_[A-Za-z0-9]{40}$/);
    await expect(page.getByText('Queue times app created. Copy it now')).toBeVisible();
    await expect(name).toHaveValue('');
    const key = await secret.inputValue();
    await page.getByRole('button', { name: 'Copy key' }).click();
    await expect(page.getByText('Key copied.')).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(key);
    await expect(list.getByRole('listitem')).toHaveCount(1);
    await expect(list).toContainText(`${key.slice(0, 12)}…`);
    await expect(list).toContainText(/Created \d{1,2} [A-Z][a-z]+ \d{4} · Never used/);
    await rest(page);
    await expectAccessible(page);
    await page.emulateMedia({ colorScheme: 'dark' });
    await rest(page);
    await expectAccessible(page);

    await page.reload();
    await expect(list.getByRole('listitem')).toHaveCount(1);
    await expect(secret).toHaveCount(0);
    expect(await page.content()).not.toContain(key);

    for (let number = 2; number <= 5; number++) {
        // biome-ignore lint/performance/noAwaitInLoops: each key is created after the one before
        await name.fill(`Key ${number}`);
        await create.click();
        await expect(list.getByRole('listitem')).toHaveCount(number);
    }
    const fifth = await secret.inputValue();
    browserErrors.allow('/settings/api-keys', 422);
    await name.fill('Key 6');
    await create.click();
    await expect(page.getByRole('alert')).toHaveText('You already have 5 active keys. Revoke one to create another.');
    // A refused create leaves the last key there to copy
    await expect(secret).toHaveValue(fifth);
    await rest(page);
    await expectAccessible(page);

    await page.setViewportSize({ width: 320, height: 640 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await list.getByRole('button', { name: 'Revoke Queue times app' }).click();
    await expect(list.getByRole('listitem')).toHaveCount(4);
    await expect(page.getByText('Queue times app revoked.')).toBeVisible();
    await expect(name).toBeFocused();
    await expect(secret).toHaveValue(fifth);
    await list.getByRole('button', { name: 'Revoke Key 5' }).click();
    await expect(secret).toHaveCount(0);
    await expect(list.getByRole('listitem')).toHaveCount(3);
    await name.fill('Replacement');
    await create.click();
    await expect(list.getByRole('listitem')).toHaveCount(4);
    await expect(secret).toBeVisible();
});
