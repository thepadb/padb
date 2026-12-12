import { Head } from '@inertiajs/react';
import { ContributorTerms } from '@/components/contributor-terms';
import { pageHeading, quietNote } from '@/components/text';
import type { TermsProps } from '@/generated/types';

export default function Terms({ termsVersion }: TermsProps) {
    return (
        <>
            <Head title="Contributor terms" />
            <h1 className={pageHeading}>Contributor terms</h1>
            <p className={`${quietNote} mt-2`}>
                Version <span className="tabular-nums">{termsVersion}</span>
            </p>
            <ContributorTerms className="mt-6" />
        </>
    );
}
