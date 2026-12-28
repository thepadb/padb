import { Link } from '@inertiajs/react';
import { RideModelRevisions } from '@/components/ride-model-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/ride_models';
import type { RideModelRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function RideModelRemoved({ id, removed_at, revisions }: RideModelRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Ride Model removed</h1>
            <p className="mt-2">
                This Ride Model was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Ride Models
            </Link>
            <Section title="Revisions">
                <RideModelRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
