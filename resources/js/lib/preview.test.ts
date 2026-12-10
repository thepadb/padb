import { describe, expect, it } from 'vitest';
import { previewChildren } from './preview';

describe('previewChildren', () => {
    it('shows every child when there are 3 or fewer, with none more', () => {
        expect(previewChildren(['Alpha', 'Beta', 'Gamma'])).toEqual({ shown: ['Alpha', 'Beta', 'Gamma'], more: 0 });
    });

    it('shows the first 3 and counts the rest', () => {
        expect(previewChildren(['Alpha', 'Beta', 'Gamma', 'Delta', 'Epsilon'])).toEqual({
            shown: ['Alpha', 'Beta', 'Gamma'],
            more: 2,
        });
    });

    it('shows nothing when there are no children', () => {
        expect(previewChildren([])).toEqual({ shown: [], more: 0 });
    });
});
