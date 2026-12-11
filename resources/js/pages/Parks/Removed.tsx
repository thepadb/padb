import { Link } from '@inertiajs/react';
import { ParkRevisions } from '@/components/park-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { ParkRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function ParkRemoved({ id, removed_at, revisions }: ParkRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Park removed</h1>
            <p className="mt-2">
                This Park was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href="/parks" className={`${textLink} ${touchTarget}`}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <ParkRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
