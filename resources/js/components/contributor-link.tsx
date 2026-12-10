import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { textLink } from '@/components/text';
import { show } from '@/generated/routes/contributors';

export function ContributorLink({ username, className }: { username: string; className?: string }) {
    return (
        <Link href={show.url({ username })} className={cn(textLink, className)}>
            {username}
        </Link>
    );
}
