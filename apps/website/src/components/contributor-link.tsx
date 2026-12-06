// A username, linked to its Contributor's public profile, wherever the site shows one. See ADR 0013
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import type { ReactNode } from 'react';
import { textLink } from '@/components/text';

/** A link to `username`'s profile, reading as the username unless `children` are given. */
export function ContributorLink({
    username,
    className,
    children,
}: {
    username: string;
    className?: string;
    children?: ReactNode;
}) {
    return (
        <Link to="/contributors/$username" params={{ username }} className={cn(textLink, className)}>
            {children ?? username}
        </Link>
    );
}
