import { Link } from '@inertiajs/react';
import { Section } from '@/components/sheet';
import { RevisionList } from '@/components/revision-list';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/parks';
import type { ShowRemovedProps } from '@/generated/types';
import type { SimplePlacedActions } from '@/lib/simple-placed';
import { dayOf } from '@/lib/revisions';

export function SimplePlacedRemoved({
    removed_at,
    revisions,
    actions,
}: ShowRemovedProps & { actions: SimplePlacedActions }) {
    return (
        <>
            <h1 className={pageHeading}>{actions.label} removed</h1>
            <p className="mt-2">
                This {actions.label} was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <RevisionList page={revisions} endpoint={actions.revisions} leading="author" />
            </Section>
        </>
    );
}
