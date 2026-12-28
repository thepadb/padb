import { Link } from '@inertiajs/react';
import { Section } from '@/components/sheet';
import { ShowRevisions } from '@/components/show-revisions';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/parks';
import type { ShowRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function ShowRemoved({ id, removed_at, revisions }: ShowRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Show removed</h1>
            <p className="mt-2">
                This Show was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <ShowRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
