// The contributor terms, whose version onboarding accepts. Their words are in src/components/contributor-terms.tsx.
// See ADR 0013
import { createFileRoute } from '@tanstack/react-router';
import { cn } from 'cn';
import { ContributorTerms } from '@/components/contributor-terms';
import { pageHeading, quietNote } from '@/components/text';
import { termsVersion } from '@/lib/terms';

export const Route = createFileRoute('/terms')({
    head: () => ({ meta: [{ title: 'Contributor terms - Parks & Attractions Database' }] }),
    component: TermsPage,
});

function TermsPage() {
    return (
        <>
            <h1 className={pageHeading}>Contributor terms</h1>
            <p className={cn(quietNote, 'mt-2')}>
                Version <span className="tabular-nums">{termsVersion}</span>
            </p>
            <ContributorTerms className="mt-6" />
        </>
    );
}
