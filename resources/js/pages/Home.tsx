import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { HomeProps } from '@/generated/types';

export default function Home(_: HomeProps) {
    return (
        <>
            <h1 className={pageHeading}>Parks & Attractions Database</h1>
            <p className="mt-2 text-muted-foreground">
                An open, community-edited database of parks, rides and attractions. Coming soon.
            </p>
            <p className="mt-6">
                <Link href="/parks" className={cn(textLink, touchTarget)}>
                    Browse Parks
                </Link>
            </p>
        </>
    );
}
