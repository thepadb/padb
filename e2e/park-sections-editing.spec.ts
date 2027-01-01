import type { ParkResource as Park } from '@/generated/types';
import type { Locator, Page } from '@playwright/test';
import { expectAccessible } from './expectations';
import { editing, heading, section, sheet, test } from './park-sheet';
import { addPark, type SeedPark } from './seed';
import { expect } from './browser-errors';

// Onboarded Contributors edit a Park's Status, Areas, Status History and Name History in place on its sheet. See
// docs/agents/design.md, "Editing in place"

async function newPark(park: Partial<SeedPark> = {}): Promise<Park> {
    return addPark({ name: 'Sectioned Park', country: 'GB-ENG', ...park });
}

/** The Park as the public API has it now, saved and not only shown. */
async function fetchPark(page: Page, id: string): Promise<Park> {
    const response = await page.request.get(`/api/v1/parks/${id}`);
    expect(response.ok()).toBe(true);
    return response.json();
}

/** The line under the name saying what the Park is now, reading `words`. */
const statusLine = (page: Page, words: string) => sheet(page).getByText(words, { exact: true });
/** A history's rows, without its heading row. */
const entries = (page: Page, title: string) =>
    section(page, title)
        .getByRole('row')
        .filter({ has: page.getByRole('cell') });
const entry = (form: Locator, position: number) => form.getByRole('group', { name: `Entry ${position}`, exact: true });

/** Chooses `status` in the Status select within `within`. */
async function chooseStatus(page: Page, within: Locator, status: string) {
    await within.getByRole('combobox', { name: /Status/ }).click();
    await page.getByRole('option', { name: status, exact: true }).click();
}

/**
 * Picks a Partial Date in `within`'s picker, in this decade so it needs no paging: a year, then a month and a day if
 * given, as "July" and "4 July 2021".
 */
async function pickDate(page: Page, within: Locator, year: string, month?: string, day?: string) {
    await within.getByRole('button', { name: /Choose a date$/ }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: year, exact: true }).click();
    if (month) await dialog.getByRole('button', { name: month, exact: true }).click();
    if (day) await dialog.getByRole('button', { name: day, exact: true }).click();
    await dialog.getByRole('button', { name: 'Save' }).click();
    await expect(dialog).toBeHidden();
}

const year = String(new Date().getFullYear() - (new Date().getFullYear() % 10) + 1);

test('"The Status changed" adds a Status History entry and updates the status line', async ({ page }) => {
    const park = await newPark({ status_history: [{ status: 'operating', began: '1980' }] });
    await editing(page, park);
    await expect(statusLine(page, 'Operating since 1980')).toBeVisible();
    await sheet(page).getByRole('button', { name: 'Edit Status', exact: true }).click();
    await sheet(page).getByRole('button', { name: 'The Status changed' }).click();
    const form = sheet(page).getByRole('form', { name: 'Change the Status' });
    await expect(form.getByRole('deletion')).toHaveText('Currently Operating since 1980');
    // The new Status is left to choose
    await expect(form.getByRole('combobox', { name: /New Status/ })).toBeFocused();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(form.getByRole('combobox', { name: /New Status/ })).toHaveAccessibleDescription(/Choose a Status\./);

    await chooseStatus(page, form, 'Closed');
    await pickDate(page, form, year);
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(form).toBeHidden();
    await expect(statusLine(page, `Closed ${year}, opened 1980`)).toBeVisible();
    await expect(sheet(page).getByRole('button', { name: 'Edit Status', exact: true })).toBeFocused();
    await expect(entries(page, 'Status History')).toHaveCount(2);
    await expect(entries(page, 'Status History').nth(1)).toHaveText(`Closed${year}`);
});

test('"Fix the current one" replaces the last Status History entry', async ({ page }) => {
    const park = await newPark({
        status_history: [
            { status: 'operating', began: '1980' },
            { status: 'closed', began: '2009' },
        ],
    });
    await editing(page, park);
    await sheet(page).getByRole('button', { name: 'Edit Status', exact: true }).click();
    await sheet(page).getByRole('button', { name: 'Fix the current one' }).click();
    const form = sheet(page).getByRole('form', { name: 'Fix the Status' });
    await expect(form.getByRole('combobox', { name: /Status/ })).toHaveText(/Closed/);
    await chooseStatus(page, form, 'Demolished');
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(statusLine(page, 'Demolished 2009, opened 1980')).toBeVisible();
    await expect(entries(page, 'Status History')).toHaveCount(2);
    await expect(entries(page, 'Status History').nth(1)).toHaveText('Demolished2009');
});

test('Areas can be added, renamed and removed, and keep their IDs across saves', async ({ page }) => {
    const park = await newPark({ areas: [{ name: 'Forbidden Valley' }, { name: 'Katanga' }, { name: 'Gloomy Wood' }] });
    // Listed by name
    const [valley, , katanga] = park.areas;
    await editing(page, park);
    const chips = section(page, 'Areas').getByRole('listitem');
    await expect(chips).toHaveText(['Forbidden Valley', 'Gloomy Wood', 'Katanga']);

    await section(page, 'Areas').getByRole('button', { name: 'Edit Areas' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Areas' });
    const area = (position: number) => form.getByRole('group', { name: `Area ${position}`, exact: true });
    await expect(area(1).getByLabel('Name')).toBeFocused();
    await area(3).getByLabel('Name').fill('Katanga Canyon');
    // The saved name, struck through beside the new one
    await expect(area(3).getByRole('deletion')).toHaveText('Currently Katanga');
    await form.getByRole('button', { name: 'Remove Area 2' }).click();
    await form.getByRole('button', { name: 'Add an Area' }).click();
    await expect(area(3).getByLabel('Name')).toBeFocused();
    await area(3).getByLabel('Name').fill('Mutiny Bay');
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(form).toBeHidden();
    await expect(chips).toHaveText(['Forbidden Valley', 'Katanga Canyon', 'Mutiny Bay']);
    const once = (await fetchPark(page, park.id)).areas;
    expect(once.map(({ name }) => name)).toEqual(['Forbidden Valley', 'Katanga Canyon', 'Mutiny Bay']);
    expect(once[0].id).toBe(valley.id);
    expect(once[1].id).toBe(katanga.id);

    // Saved again, every Area keeps its ID, the one added included
    await section(page, 'Areas').getByRole('button', { name: 'Edit Areas' }).click();
    await area(1).getByLabel('Name').fill('Forbidden Vale');
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(chips).toHaveText(['Forbidden Vale', 'Katanga Canyon', 'Mutiny Bay']);
    const twice = (await fetchPark(page, park.id)).areas;
    expect(twice.map(({ id }) => id)).toEqual(once.map(({ id }) => id));
});

test('Status History entries can be added, reordered, changed and removed', async ({ page }) => {
    const park = await newPark({
        status_history: [
            { status: 'under_construction', began: '1978' },
            { status: 'operating', began: '1980' },
            { status: 'closed', began: '2009' },
        ],
    });
    await editing(page, park);
    await section(page, 'Status History').getByRole('button', { name: 'Edit Status History' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Status History' });
    await form.getByRole('button', { name: 'Add an entry' }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(entry(form, 4).getByRole('combobox', { name: 'Status' })).toHaveAccessibleDescription(
        'Choose a Status.',
    );
    await chooseStatus(page, entry(form, 4), 'Refurbishing');
    await pickDate(page, entry(form, 4), year);
    // Refurbished before it closed
    await form.getByRole('button', { name: 'Move entry 4 up' }).click();
    await chooseStatus(page, entry(form, 4), 'Demolished');
    await expect(entry(form, 4).getByRole('deletion')).toHaveText('Currently Closed, 2009');
    await form.getByRole('button', { name: 'Remove entry 1' }).click();
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(form).toBeHidden();
    await expect(entries(page, 'Status History')).toHaveText([
        'Operating1980',
        `Refurbishing${year}`,
        'Demolished2009',
    ]);
    await expect(statusLine(page, 'Demolished 2009, opened 1980')).toBeVisible();
    await page.reload();
    await expect(entries(page, 'Status History')).toHaveText([
        'Operating1980',
        `Refurbishing${year}`,
        'Demolished2009',
    ]);
});

test('Name History entries can be added, reordered, changed and removed, and the name follows the last', async ({
    page,
}) => {
    const park = await newPark({
        name_history: [
            { name: 'Alton Park', first_used: '1924' },
            { name: 'Alton Gardens', first_used: '1950' },
        ],
    });
    await editing(page, park);
    await section(page, 'Name History').getByRole('button', { name: 'Edit Name History' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Name History' });
    await form.getByRole('button', { name: 'Add an entry' }).click();
    await entry(form, 4).getByLabel('Name').fill('Alton Towers Resort');
    await form.getByRole('button', { name: 'Remove entry 2' }).click();
    await entry(form, 1).getByLabel('Name').fill('Alton Towers Park');
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(form).toBeHidden();
    await expect(entries(page, 'Name History')).toHaveText([
        'Alton Towers Park1924',
        `${park.name}Unknown`,
        'Alton Towers ResortUnknown',
    ]);
    await expect(heading(page)).toHaveText('Alton Towers Resort');

    // The current name moved back to the end is the name again
    await section(page, 'Name History').getByRole('button', { name: 'Edit Name History' }).click();
    await form.getByRole('button', { name: 'Move entry 3 up' }).click();
    await form.getByRole('button', { name: 'Save' }).click();
    await expect(entries(page, 'Name History')).toHaveText([
        'Alton Towers Park1924',
        'Alton Towers ResortUnknown',
        `${park.name}Unknown`,
    ]);
    await expect(heading(page)).toHaveText(park.name);
});

test('a Partial Date picked as a year, a month or a day shows at that precision after saving', async ({ page }) => {
    const park = await newPark({ status_history: [] });
    await editing(page, park);
    await section(page, 'Status History').getByRole('button', { name: 'Edit Status History' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Status History' });
    const picks: Array<[string, string, string?, string?]> = [
        ['Under construction', year],
        ['Operating', year, 'July'],
        ['Closed', year, 'July', `4 July ${year}`],
    ];
    for (const [position, [status, ...date]] of picks.entries()) {
        // biome-ignore lint/performance/noAwaitInLoops: each entry is added after the one before
        await form.getByRole('button', { name: 'Add an entry' }).click();
        await chooseStatus(page, entry(form, position + 1), status);
        await pickDate(page, entry(form, position + 1), ...(date as [string, string?, string?]));
    }
    await form.getByRole('button', { name: 'Save' }).click();

    await expect(entries(page, 'Status History')).toHaveText([
        `Under construction${year}`,
        `OperatingJuly ${year}`,
        `Closed4 July ${year}`,
    ]);

    // The same for Name History's First used
    await section(page, 'Name History').getByRole('button', { name: 'Edit Name History' }).click();
    const names = sheet(page).getByRole('form', { name: 'Edit the Name History' });
    await pickDate(page, entry(names, 1), year, 'July');
    await names.getByRole('button', { name: 'Save' }).click();
    await expect(entries(page, 'Name History')).toHaveText([`${park.name}July ${year}`]);
});

test('the last name in the Name History can’t be removed', async ({ page }) => {
    const park = await newPark({ name_history: [{ name: 'Alton Park', first_used: '1924' }] });
    await editing(page, park);
    await section(page, 'Name History').getByRole('button', { name: 'Edit Name History' }).click();
    const form = sheet(page).getByRole('form', { name: 'Edit the Name History' });
    await expect(form.getByText('A Park needs a name', { exact: false })).toHaveCount(0);
    await form.getByRole('button', { name: 'Remove entry 1' }).click();
    // Focus moves to the last one's ×, which says why it does nothing
    const last = form.getByRole('button', { name: 'Remove entry 1' });
    await expect(last).toBeFocused();
    await expect(last).toBeDisabled();
    await expect(last).toHaveAccessibleDescription('A Park needs a name, so its last one can’t be removed.');
    await last.click({ force: true });
    await expect(entry(form, 1).getByLabel('Name')).toHaveValue(park.name);
});

test('blank Area and Name History names show errors beside them', async ({ page }) => {
    const park = await newPark({ areas: [{ name: 'Katanga' }] });
    await editing(page, park);
    await section(page, 'Areas').getByRole('button', { name: 'Edit Areas' }).click();
    const areas = sheet(page).getByRole('form', { name: 'Edit the Areas' });
    await areas.getByRole('button', { name: 'Add an Area' }).click();
    await areas.getByRole('button', { name: 'Save' }).click();
    const blankArea = areas.getByRole('group', { name: 'Area 2', exact: true }).getByLabel('Name');
    await expect(blankArea).toHaveAccessibleDescription('Enter the Area’s name.');
    await expect(
        areas.getByRole('group', { name: 'Area 1', exact: true }).getByLabel('Name'),
    ).not.toHaveAccessibleDescription(/Enter/);

    await section(page, 'Name History').getByRole('button', { name: 'Edit Name History' }).click();
    const names = sheet(page).getByRole('form', { name: 'Edit the Name History' });
    await entry(names, 1).getByLabel('Name').fill(' ');
    await names.getByRole('button', { name: 'Save' }).click();
    await expect(entry(names, 1).getByLabel('Name')).toHaveAccessibleDescription('Enter the Park’s name.');
    // Nothing was saved
    await names.getByRole('button', { name: 'Cancel' }).click();
    await expect(heading(page)).toHaveText(park.name);
});

test('reordering works with only a keyboard', async ({ page }) => {
    const park = await newPark({ name_history: [{ name: 'Alton Park', first_used: '1924' }] });
    await editing(page, park);
    const pencil = section(page, 'Name History').getByRole('button', { name: 'Edit Name History' });
    await pencil.focus();
    await page.keyboard.press('Enter');
    const form = sheet(page).getByRole('form', { name: 'Edit the Name History' });
    await expect(entry(form, 1).getByLabel('Name')).toBeFocused();

    /** Tabs forward until `target`, after the focused element, has focus. */
    const tabTo = (target: Locator) =>
        expect(async () => {
            await page.keyboard.press('Tab');
            await expect(target).toBeFocused({ timeout: 100 });
        }).toPass({ timeout: 5000 });
    await tabTo(form.getByRole('button', { name: 'Move entry 1 down' }));
    await page.keyboard.press('Enter');
    // Focus stays with the moved entry, now last, on the way it can still go
    await expect(form.getByRole('button', { name: 'Move entry 2 up' })).toBeFocused();
    await expect(form.getByRole('status')).toHaveText('Moved to 2 of 2.');
    await expect(entry(form, 2).getByLabel('Name')).toHaveValue('Alton Park');
    await tabTo(form.getByRole('button', { name: 'Save' }));
    await page.keyboard.press('Enter');

    await expect(form).toBeHidden();
    await expect(pencil).toBeFocused();
    await expect(heading(page)).toHaveText('Alton Park');
    await expect(entries(page, 'Name History')).toHaveText([`${park.name}Unknown`, 'Alton Park1924']);
});

for (const colorScheme of ['light', 'dark'] as const) {
    for (const width of [1280, 320]) {
        test.describe(`in ${colorScheme} at ${width}px`, () => {
            test.use({ colorScheme, viewport: { width, height: 800 } });

            test('passes axe with each section being edited', async ({ page }) => {
                const park = await newPark({
                    status_history: [{ status: 'operating', began: '1980' }],
                    name_history: [{ name: 'Alton Park', first_used: '1924' }],
                    areas: [{ name: 'Katanga' }],
                });
                await editing(page, park);
                await sheet(page).getByRole('button', { name: 'Edit Status', exact: true }).click();
                await expectAccessible(page);
                await sheet(page).getByRole('button', { name: 'The Status changed' }).click();
                for (const title of ['Areas', 'Status History', 'Name History']) {
                    // biome-ignore lint/performance/noAwaitInLoops: one click at a time
                    await section(page, title)
                        .getByRole('button', { name: `Edit ${title}` })
                        .click();
                }
                // Changed and added entries, and an error showing
                await entry(sheet(page).getByRole('form', { name: 'Edit the Name History' }), 1)
                    .getByLabel('Name')
                    .fill('Alton Gardens');
                const areas = sheet(page).getByRole('form', { name: 'Edit the Areas' });
                await areas.getByRole('button', { name: 'Add an Area' }).click();
                await areas.getByRole('button', { name: 'Save' }).click();
                await expect(
                    areas.getByRole('group', { name: 'Area 2' }).getByLabel('Name'),
                ).toHaveAccessibleDescription('Enter the Area’s name.');
                // The pointer stays on Save after the click, so axe would judge the shared Button's hover colour
                await page.mouse.move(0, 0);
                await expectAccessible(page);
                // Never wider than the screen
                expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);

                // Fixing the current Status, the other way in
                await sheet(page)
                    .getByRole('form', { name: 'Change the Status' })
                    .getByRole('button', { name: 'Cancel' })
                    .click();
                await sheet(page).getByRole('button', { name: 'Edit Status', exact: true }).click();
                await sheet(page).getByRole('button', { name: 'Fix the current one' }).click();
                await expect(sheet(page).getByRole('form', { name: 'Fix the Status' })).toBeVisible();
                await page.mouse.move(0, 0);
                await expectAccessible(page);
            });
        });
    }
}
