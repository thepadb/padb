import { afterEach, describe, expect, test, vi } from 'vitest';
import { countries, countryGroups, countryName, flag, isCountry } from './country';

describe('isCountry', () => {
    test("accepts officially assigned codes and the UK's countries", () => {
        expect(isCountry('FR')).toBe(true);
        expect(isCountry('GB-SCT')).toBe(true);
        expect(isCountry('AQ')).toBe(true);
    });

    test('refuses codes the API refuses', () => {
        for (const code of ['XX', 'XK', 'GB', 'UK', 'GB-XXX', 'gb-eng', 'GBR', '']) {
            expect(isCountry(code)).toBe(false);
        }
    });
});

describe('countries', () => {
    test('holds every officially assigned code once, with the UK as its four countries', () => {
        expect(countries).toHaveLength(252);
        expect(new Set(countries.map(country => country.code)).size).toBe(252);
    });

    test('runs in order of English name, as people look for them', () => {
        const names = countries.map(country => country.name);
        expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, 'en-GB')));
    });
});

describe('countryGroups', () => {
    test("puts the UK's countries together between its neighbours by name", () => {
        const [before, uk, after] = countryGroups;
        expect(before?.countries.at(-1)?.name).toBe('United Arab Emirates');
        expect(uk?.name).toBe('United Kingdom');
        expect(uk?.countries.map(country => country.name)).toEqual([
            'England',
            'Northern Ireland',
            'Scotland',
            'Wales',
        ]);
        expect(after?.countries[0]?.name).toBe('United States');
    });

    test('holds every country once', () => {
        const codes = countryGroups.flatMap(group => group.countries.map(country => country.code));
        expect(codes.sort()).toEqual(countries.map(country => country.code).sort());
    });
});

describe('countryName', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        vi.resetModules();
    });

    test("is the country's English name", () => {
        expect(countryName('GB-ENG')).toBe('England');
        expect(countryName('CI')).toBe("Côte d'Ivoire");
    });

    // The server and each browser carry their own locale data, so names taken from it would differ between them
    test("never depends on the runtime's locale data", async () => {
        const ours = countries;
        vi.stubGlobal('Intl', {
            ...Intl,
            DisplayNames: class {
                of = () => 'Somewhere';
            },
        });
        vi.resetModules();
        const fresh = await import('./country');
        expect(fresh.countries).toEqual(ours);
        expect(fresh.countryName('FK')).toBe('Falkland Islands');
    });
});

describe('flag', () => {
    test("is the country's flag emoji, from its code's regional indicators", () => {
        expect(flag('NO')).toBe('🇳🇴');
    });

    test("is a UK country's own flag, or the UK's for Northern Ireland, which has none", () => {
        expect(flag('GB-ENG')).toBe('🏴󠁧󠁢󠁥󠁮󠁧󠁿');
        expect(flag('GB-SCT')).toBe('🏴󠁧󠁢󠁳󠁣󠁴󠁿');
        expect(flag('GB-WLS')).toBe('🏴󠁧󠁢󠁷󠁬󠁳󠁿');
        expect(flag('GB-NIR')).toBe('🇬🇧');
    });
});
