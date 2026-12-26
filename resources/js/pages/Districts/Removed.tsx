import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { DistrictRevisions } from '@/components/district-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index as destinationsIndex } from '@/generated/routes/destinations';
import type { DistrictRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function DistrictRemoved({ id, removed_at, revisions }: DistrictRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>District removed</h1>
            <p className="mt-2">
                This District was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={destinationsIndex.url()} className={cn(textLink, touchTarget)}>
                Back to Destinations
            </Link>
            <Section title="Revisions">
                <DistrictRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
