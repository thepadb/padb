import { Link } from '@inertiajs/react';
import { EventRevisions } from '@/components/event-editors';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/parks';
import type { EventRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function EventRemoved({ id, removed_at, revisions }: EventRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Event removed</h1>
            <p className="mt-2">
                This Event was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <EventRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
