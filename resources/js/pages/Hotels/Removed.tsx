import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { HotelRevisions } from '@/components/hotel-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index as destinationsIndex } from '@/generated/routes/destinations';
import type { HotelRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function HotelRemoved({ id, removed_at, revisions }: HotelRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Hotel removed</h1>
            <p className="mt-2">
                This Hotel was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={destinationsIndex.url()} className={cn(textLink, touchTarget)}>
                Back to Destinations
            </Link>
            <Section title="Revisions">
                <HotelRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
