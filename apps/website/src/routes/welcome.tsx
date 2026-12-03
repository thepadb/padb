// Onboarding, after a person's first sign-in: a public username and the contributor terms; or deleting the account,
// which is also where a deletion that failed part way is finished. See ADR 0013
import { Form } from '@base-ui/react/form';
import { createFileRoute, Link, redirect, useRouter } from '@tanstack/react-router';
import { useId, useState } from 'react';
import { DeleteAccount } from '@/components/delete-account';
import { Section } from '@/components/sheet';
import { pageHeading, textLink } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { UsernameField } from '@/components/username-field';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { onboard } from '@/lib/onboarding';
import { pathOnThisSite } from '@/lib/redirect';
import { termsVersion } from '@/lib/terms';
import { useHydrated } from '@/lib/use-hydrated';
import { usernameProblem } from '@/lib/username';

type Search = { redirect?: string };

export const Route = createFileRoute('/welcome')({
    validateSearch: (search: Record<string, unknown>): Search => ({ redirect: pathOnThisSite(search.redirect) }),
    beforeLoad: ({ context: { viewer }, search }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/welcome' } });
        // Onboarding happens once; later sign-ins skip it
        if (viewer.username) throw redirect({ to: search.redirect ?? '/' });
    },
    head: () => ({ meta: [{ title: 'Welcome - Parks & Attractions Database' }] }),
    component: WelcomePage,
});

type Errors = Partial<Record<'username' | 'terms', string>>;

function WelcomePage() {
    const { redirect: to } = Route.useSearch();
    const router = useRouter();
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [failure, setFailure] = useState('');
    const [busy, setBusy] = useState(false);
    // Base UI links a checkbox to its label only once hydrated, so it's named from the server's HTML too
    const termsLabel = useId();
    return (
        <>
            <h1 className={pageHeading}>Welcome to PADB</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">
                Choose the username shown beside your edits, and accept the contributor terms, to start editing.
            </p>
            <Form
                aria-label="Welcome"
                errors={errors}
                noValidate
                className="mt-6 grid max-w-sm gap-5"
                onFormSubmit={async (values: Record<string, unknown>) => {
                    const username = String(values.username ?? '').trim();
                    const found: Errors = {};
                    const problem = usernameProblem(username);
                    if (problem) found.username = problem;
                    if (values.terms !== true) found.terms = 'Accept the contributor terms to continue.';
                    setErrors(found);
                    setFailure('');
                    if (Object.keys(found).length > 0) return;
                    setBusy(true);
                    const result = await onboard({ data: { username, termsVersion } });
                    setBusy(false);
                    if (result && 'username' in result) return setErrors({ username: result.username });
                    if (result) return setFailure(result.failure);
                    await router.invalidate();
                    await router.navigate({ to: to ?? '/' });
                }}
            >
                <UsernameField description="Everyone can see it." />
                <Field name="terms">
                    <FieldLabel id={termsLabel} className="flex items-center gap-3 font-normal">
                        <Checkbox aria-labelledby={termsLabel} />I accept the contributor terms
                    </FieldLabel>
                    <FieldDescription>
                        <Link to="/terms" target="_blank" className={textLink}>
                            Read the contributor terms
                        </Link>{' '}
                        (opens in a new tab)
                    </FieldDescription>
                    <FieldError />
                </Field>
                <p role="alert" className="text-sm font-medium text-destructive empty:hidden">
                    {failure}
                </p>
                {/* Only once hydrated: pressed before then, it would do nothing */}
                <div>
                    {hydrated
                    // Focusable while it sends, so focus isn't dropped
                    && (
                        <Button type="submit" disabled={busy} focusableWhenDisabled>
                            Start editing
                        </Button>
                    )}
                </div>
            </Form>
            {/* Signed in with no Contributor is also where a deletion that failed part way lands, to be tried again */}
            <Section title="Delete account" className="mt-10 pb-0">
                <DeleteAccount />
            </Section>
        </>
    );
}
