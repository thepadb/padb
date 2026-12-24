import { Link } from '@inertiajs/react';
import { ManufacturerRevisions } from '@/components/manufacturer-revisions';
import { Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index } from '@/generated/routes/manufacturers';
import type { ManufacturerRemovedProps } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

export default function ManufacturerRemoved({ id, removed_at, revisions }: ManufacturerRemovedProps) {
    return (
        <>
            <h1 className={pageHeading}>Manufacturer removed</h1>
            <p className="mt-2">
                This Manufacturer was removed on <time dateTime={removed_at}>{dayOf(removed_at)}</time>.
            </p>
            <Link href={index.url()} className={`${textLink} ${touchTarget}`}>
                Back to Manufacturers
            </Link>
            <Section title="Revisions">
                <ManufacturerRevisions id={id} page={revisions} />
            </Section>
        </>
    );
}
