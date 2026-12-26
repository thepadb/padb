import { expect, test } from './browser-errors';
import { expectAccessible } from './expectations';
import { addPark, fixtureSql } from './seed';

test('opens Resort Parks and standalone Parks at the Destination level', async ({ page }) => {
    const country = 'LU';
    const nested = await addPark({ name: 'Nested Destination Park', country });
    const standalone = await addPark({ name: 'Standalone Destination Park', country });
    const resortName = 'Browse Destination Resort';
    const resort = fixtureSql(
        `WITH created AS (
            INSERT INTO resorts (id, name, country, created_at, updated_at)
            VALUES (uuidv7(), :'name', :'country', now(), now()) RETURNING id
        ), linked AS (
            UPDATE parks SET resort_id = created.id FROM created WHERE parks.id = :'park' RETURNING created.id
        )
        SELECT id FROM linked;`,
        { name: resortName, country, park: nested.id },
    );
    const ride = fixtureSql(
        `WITH created AS (
            INSERT INTO rides (id, park_id, name, category, created_at, updated_at)
            VALUES (uuidv7(), :'park', 'Destination Carousel', 'flat', now(), now()) RETURNING id
        )
        SELECT id FROM created;`,
        { park: nested.id },
    );

    await page.goto('/');
    const browse = page.getByRole('navigation', { name: 'Browse' });
    const countryButton = browse.getByRole('button', { name: 'Luxembourg' });
    await countryButton.click();
    const destinations = browse.getByRole('list', { name: 'Destinations in Luxembourg' });
    const resortLink = destinations.getByRole('link', { name: resortName });
    const resortButton = destinations.getByRole('button', { name: `Parks at ${resortName}` });
    const resortParks = destinations.getByRole('list', { name: `Parks at ${resortName}` });
    await expect(resortLink).toHaveAttribute('href', new RegExp(`^/resorts/${resort}`));
    await expect(destinations.getByRole('link', { name: nested.name })).toHaveCount(0);
    await resortButton.focus();
    await page.keyboard.press('Space');
    await expect(resortButton).toHaveAttribute('aria-expanded', 'true');
    await expect(resortParks.getByRole('link', { name: nested.name })).toBeVisible();
    await expectAccessible(page);

    const main = page.getByRole('main');
    await destinations.getByRole('link', { name: standalone.name }).click();
    await expect(main.getByRole('heading', { level: 1, name: standalone.name })).toBeVisible();
    await expect(destinations.getByRole('link', { name: standalone.name })).toHaveAttribute('aria-current', 'page');

    await page.goto(`/resorts/${resort}`);
    await expect(resortLink).toHaveAttribute('aria-current', 'page');
    await expect(resortButton).toHaveAttribute('aria-expanded', 'true');
    await resortParks.getByRole('link', { name: nested.name }).click();
    await expect(resortParks.getByRole('link', { name: nested.name })).toHaveAttribute('aria-current', 'page');
    await expect(resortLink).not.toHaveAttribute('aria-current', 'page');

    await page.goto(`/rides/${ride}`);
    await expect(countryButton).toHaveAttribute('aria-expanded', 'true');
    await expect(resortButton).toHaveAttribute('aria-expanded', 'true');
    await expect(browse.getByRole('link', { name: 'Destination Carousel' })).toHaveAttribute('aria-current', 'page');
    await expect(browse.locator('[aria-current="page"]')).toHaveCount(1);
});

test('Destinations sits beside Parks in the top nav and opens its list', async ({ page }) => {
    await page.goto('/');
    const nav = page.getByRole('navigation', { name: 'Main' });
    await expect(nav.getByRole('link').first()).toHaveText('Parks');
    await expect(nav.getByRole('link').nth(1)).toHaveText('Destinations');
    const destinations = nav.getByRole('link', { name: 'Destinations' });
    await destinations.click();
    await expect(page).toHaveURL('/destinations');
    await expect(destinations).toHaveAttribute('aria-current', 'page');
    await expect(page.getByRole('main').getByRole('heading', { name: 'Destinations', level: 1 })).toBeVisible();
    await expectAccessible(page);
});
