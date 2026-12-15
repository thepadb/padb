import { Form } from '@base-ui/react/form';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { WelcomeFields } from './Welcome';

vi.mock('@/lib/use-hydrated', () => ({ useHydrated: () => true }));

const draft = { username: 'Reader', password: 'a welcome password', termsAccepted: true };

describe('Welcome fields', () => {
    it.each([{ username: ' ' }, { password: '' }, { termsAccepted: false }])(
        'disables submission when a required field is missing: %j',
        missing => {
            const html = renderToStaticMarkup(
                createElement(WelcomeFields, {
                    draft: { ...draft, ...missing },
                    onChange: () => {},
                    errors: {},
                    processing: false,
                }),
            );
            expect(html).toMatch(/<button[^>]* disabled=""[^>]*>Finish onboarding<\/button>/);
        },
    );

    it('keeps the draft rendered and lets the user retry after a validation error', () => {
        const errors = { username: 'That username is taken. Choose another.' };
        const html = renderToStaticMarkup(
            createElement(
                Form,
                { errors },
                createElement(WelcomeFields, {
                    draft,
                    onChange: () => {},
                    errors,
                    processing: false,
                }),
            ),
        );
        expect(html).toContain('That username is taken. Choose another.');
        expect(html).toContain('value="Reader"');
        expect(html).toContain('value="a welcome password"');
        expect(html).toContain('aria-checked="true"');
        const submit = html.match(/<button[^>]*>Finish onboarding<\/button>/)?.[0];
        expect(submit).toBeDefined();
        expect(submit).not.toMatch(/\sdisabled=/);
    });
});
