import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ResortRevisions } from '@/components/resort-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index as parksIndex } from '@/generated/routes/parks';
import type { ResortRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function ResortRemoved({ id, removed_at, revisions }: ResortRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Resort removed</h1>
            <p className="mt-2">
                This Resort was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                Back to Parks
            </Link>
            <Section title="Revisions">
                <ResortRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
