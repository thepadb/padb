import { describe, expect, it } from 'vitest';
import { pathOnThisSite } from './redirect';

describe('pathOnThisSite', () => {
    it('keeps a path on this site, with its query', () => {
        expect(pathOnThisSite('/parks?country=GB')).toBe('/parks?country=GB');
    });

    it.each([
        ['another site', 'https://example.com/'],
        ['a protocol-relative URL', '//example.com'],
        ['a backslash browsers read as a slash', '/\\example.com'],
        ['a relative path', 'parks'],
        ['a non-string', 42],
        ['nothing', undefined],
    ])('refuses %s', (_, value) => {
        expect(pathOnThisSite(value)).toBeUndefined();
    });
});
