// Accepting changed contributor terms on a page of their own, for pages that are an edit, such as /parks/new: a
// Contributor who accepted an older version reads the new one and accepts it, then goes back. Edits in place ask in a
// dialog instead (src/components/terms-gate.tsx). See ADR 0013
import { createFileRoute, redirect, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { ContributorTerms } from '@/components/contributor-terms';
import { AcceptTermsForm } from '@/components/terms-gate';
import { pageHeading, quietNote } from '@/components/text';
import { pathOnThisSite } from '@/lib/redirect';
import { termsVersion } from '@/lib/terms';
import { needsTerms } from '@/lib/viewer';

type Search = { redirect?: string };

export const Route = createFileRoute('/accept-terms')({
    validateSearch: (search: Record<string, unknown>): Search => ({ redirect: pathOnThisSite(search.redirect) }),
    // Someone signed in but not onboarded is sent to the welcome page by the root route first
    beforeLoad: ({ context: { viewer }, location, search }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: location.href } });
        // Nothing to accept: on the current terms already, or the internal API can't say
        if (!needsTerms(viewer)) throw redirect({ to: search.redirect ?? '/' });
    },
    head: () => ({ meta: [{ title: 'The contributor terms have changed - Parks & Attractions Database' }] }),
    component: AcceptTermsPage,
});

function AcceptTermsPage() {
    const { redirect: to } = Route.useSearch();
    const router = useRouter();
    return (
        <>
            <h1 className={pageHeading}>The contributor terms have changed</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">
                Accept the new version to keep editing. Your edits so far stay as they are.
            </p>
            <p className={cn(quietNote, 'mt-2')}>
                Version <span className="tabular-nums">{termsVersion}</span>
            </p>
            <ContributorTerms className="mt-6" />
            <AcceptTermsForm
                className="mt-8 max-w-sm"
                onAccepted={async () => {
                    await router.invalidate();
                    await router.navigate({ to: to ?? '/' });
                }}
            />
        </>
    );
}
