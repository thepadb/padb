import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { textLink, touchTarget } from '@/components/text';
import { show } from '@/generated/routes/resorts';
import type { ResortLink } from '@/generated/types';

export function resortParam({ id, slug }: ResortLink): string {
    return slug ? `${id}-${slug}` : id;
}

export function ResortBreadcrumb({ resort }: { resort: ResortLink }) {
    return (
        <Link href={show.url({ resort: resortParam(resort) })} className={cn(textLink, touchTarget)}>
            {resort.name}
        </Link>
    );
}
