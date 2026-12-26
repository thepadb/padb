import { Link } from '@inertiajs/react';
import { OperatorRevisions } from '@/components/operator-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/operators';
import type { OperatorRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function OperatorRemoved({ id, removed_at, revisions }: OperatorRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Operator removed</h1>
            <p className="mt-2">
                This Operator was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Operators
            </Link>
            <Section title="Revisions">
                <OperatorRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
