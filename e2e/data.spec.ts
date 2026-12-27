import { randomUUID } from 'node:crypto';
import { expect, test } from './browser-errors';
import { expectAccessible } from './expectations';
import { fixtureSql } from './seed';

test('the public Data page explains reuse and shows downloads only once published', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('contentinfo').getByRole('link', { name: 'Data', exact: true }).click();
    await expect(page).toHaveURL('/data');
    const main = page.getByRole('main');
    await expect(main.getByRole('heading', { level: 1, name: 'Data' })).toBeVisible();

    const latest = main.getByRole('region', { name: 'Latest Dump' });
    await expect(latest.getByText('No Dump has been published yet.')).toBeVisible();
    await expect(latest.getByRole('link')).toHaveCount(0);
    await expectAccessible(page);

    const id = randomUUID();
    const cursor = '00000000000000420000000000000017';
    const files = [
        { path: 'latest/parks.jsonl', format: 'jsonl', record_type: 'park', size: 1234 },
        { path: 'latest/parks.csv', format: 'csv', record_type: 'park', size: 432 },
        { path: 'latest/parks.sql', format: 'sql', record_type: 'park', size: 753 },
        { path: 'latest/LICENSE.txt', format: 'txt', size: 2048 },
    ];
    fixtureSql(
        "INSERT INTO dumps (id, created_at, cursor, files) VALUES (:'id', '2026-12-16 10:30:00+00', :'cursor', :'files');",
        { id, cursor, files: JSON.stringify(files) },
    );
    try {
        await page.reload();
        await expect(latest.getByText('Made on 16 December 2026 at 10:30 UTC')).toBeVisible();
        await expect(latest.getByRole('link', { name: 'parks.jsonl' })).toHaveAttribute(
            'href',
            'https://downloads.example.com/latest/parks.jsonl',
        );
        await expect(latest.getByRole('link', { name: 'LICENSE.txt' })).toHaveAttribute(
            'href',
            'https://downloads.example.com/latest/LICENSE.txt',
        );
        await expect(latest.getByRole('link', { name: 'parks.csv' })).toHaveAttribute(
            'href',
            'https://downloads.example.com/latest/parks.csv',
        );
        await expect(latest.getByText('1,234 bytes')).toBeVisible();
        await expect(latest.getByText('432 bytes')).toBeVisible();
        await expect(latest.getByRole('link', { name: 'parks.sql' })).toHaveAttribute(
            'href',
            'https://downloads.example.com/latest/parks.sql',
        );
        await expect(latest.getByText('753 bytes')).toBeVisible();
        await expect(latest.getByText('2,048 bytes')).toBeVisible();

        const licence = main.getByRole('region', { name: 'Licence and attribution' });
        await expect(licence.getByRole('link', { name: 'Open Database License (ODbL) 1.0' })).toBeVisible();
        await expect(licence.getByText(/Contains information from Parks & Attractions Database/)).toBeVisible();
        await expect(
            main.getByRole('region', { name: 'Change Feed' }).getByText(`GET /api/v1/changes?after=${cursor}`),
        ).toBeVisible();

        await expectAccessible(page);
        await page.emulateMedia({ colorScheme: 'dark' });
        await expectAccessible(page);
    } finally {
        fixtureSql("DELETE FROM dumps WHERE id = :'id';", { id });
    }
});
