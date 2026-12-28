import { Link } from '@inertiajs/react';
import { RideRevisions } from '@/components/ride-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/parks';
import type { RideRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function RideRemoved({ id, removed_at, revisions }: RideRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Ride removed</h1>
            <p className="mt-2">
                This Ride was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <RideRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
