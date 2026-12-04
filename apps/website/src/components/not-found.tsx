// What a page says when there is nothing at its address: never anything, or a record since removed. See ADR 0012
import { Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { removedOn } from '@/lib/revisions';

/** Nothing has ever been at this address, as far as anyone can tell. */
export function NotFound() {
    return (
        <>
            <h1 className={pageHeading}>Not found</h1>
            <p className="mt-2 text-muted-foreground">There is nothing at this address. The link may be wrong.</p>
            <HomeLink />
        </>
    );
}

/** A record, such as a Park (`what`), was here but has been Removed, at `removedAt`. See GLOSSARY.md */
export function Removed({ what, removedAt }: { what: string; removedAt: string }) {
    return (
        <>
            <h1 className={pageHeading}>Removed</h1>
            <p className="mt-2 text-muted-foreground">
                This {what} was removed {removedOn(removedAt)}. The link is right, but it’s gone for good.
            </p>
            <HomeLink />
        </>
    );
}

function HomeLink() {
    return (
        <p className="mt-6">
            <Link to="/" className={cn(textLink, touchTarget)}>
                Go to the home page
            </Link>
        </p>
    );
}
