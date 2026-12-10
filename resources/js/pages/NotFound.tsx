import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { NotFoundProps } from '@/generated/types';
import { show as home } from '@/generated/routes/home';

export default function NotFound({ status }: NotFoundProps) {
    return (
        <div data-status={status}>
            <h1 className={pageHeading}>Not found</h1>
            <p className="mt-2 text-muted-foreground">There is nothing at this address. The link may be wrong.</p>
            <p className="mt-6">
                <Link href={home.url()} className={cn(textLink, touchTarget)}>
                    Go to the home page
                </Link>
            </p>
        </div>
    );
}
