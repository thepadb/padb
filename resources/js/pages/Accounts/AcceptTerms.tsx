import { ContributorTerms } from '@/components/contributor-terms';
import { AcceptTermsForm } from '@/components/terms-gate';
import { pageHeading, quietNote } from '@/components/text';
import type { AcceptTermsProps } from '@/generated/types';

export default function AcceptTerms({ redirect, termsVersion }: AcceptTermsProps) {
    return (
        <>
            <h1 className={pageHeading}>The contributor terms have changed</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">
                Accept the new version to keep editing. Your edits so far stay as they are.
            </p>
            <p className={`${quietNote} mt-2`}>
                Version <span className="tabular-nums">{termsVersion}</span>
            </p>
            <ContributorTerms className="mt-6" />
            <AcceptTermsForm className="mt-8 max-w-sm" termsVersion={termsVersion} redirect={redirect} />
        </>
    );
}
