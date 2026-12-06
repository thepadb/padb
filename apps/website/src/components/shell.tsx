import { Dialog } from '@base-ui/react/dialog';
import { cn } from 'cn';
import { Link, useRouter, useRouterState } from '@tanstack/react-router';
import {
    ClipboardCheckIcon,
    LayoutGridIcon,
    ListTreeIcon,
    LogOutIcon,
    PlusIcon,
    SettingsIcon,
    UserIcon,
    XIcon,
} from 'lucide-react';
import type * as React from 'react';
import { useEffect, useRef, useState } from 'react';
import { touchTarget } from '@/components/text';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { authClient } from '@/lib/auth-client';
import { accountInitial, canEdit, canReview, type Viewer } from '@/lib/viewer';
import { sourceCodeLink } from '@/lib/source-code';
import { useHydrated } from '@/lib/use-hydrated';

const sourceCode = sourceCodeLink(import.meta.env.VITE_COMMIT_SHA);

/** A link in the header, in `secondary` while its page is open. */
const headerLink = 'rounded-md px-2.5 hover:bg-muted [&.active]:bg-secondary [&.active]:text-secondary-foreground';

/** The frame of every page: header, the browse tree beside the sheet the page fills, and the footer. Below `lg`, a bottom nav instead of the tree. */
export function Shell({
    tree,
    viewer,
    children,
}: {
    tree: React.ReactNode;
    viewer: Viewer;
    children: React.ReactNode;
}) {
    return (
        // Room below the footer for the bottom nav (its `min-h-14` items and top border), which is fixed over it.
        // One column no wider than the screen, so a long email in the header shortens rather than widening the page
        <div className="grid min-h-dvh grid-cols-[minmax(0,1fr)] grid-rows-[auto_1fr_auto] pb-[calc(3.5rem+1px+env(safe-area-inset-bottom))] lg:pb-0">
            <a
                href="#content"
                className="sr-only rounded-md bg-card px-3 py-2 font-medium text-primary focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:flex focus:min-h-11 focus:items-center lg:focus:min-h-0"
            >
                Skip to content
            </a>
            <Header viewer={viewer} />
            <div className="lg:grid lg:grid-cols-[17rem_minmax(0,1fr)]">
                {/* Below lg the sheet takes the full width, and the bottom nav's Browse opens the tree */}
                {/* The tree is taken out of flow so only the sheet grows the page; it scrolls within the row instead */}
                <aside className="relative hidden min-h-64 border-r lg:block">
                    <div className="absolute inset-0">
                        <div className="sticky top-0 h-full max-h-dvh overflow-y-auto">{tree}</div>
                    </div>
                </aside>
                <div className="min-w-0 p-2 sm:p-4">
                    <main id="content" tabIndex={-1} className="rounded-lg border bg-card px-4 py-5 sm:px-8 sm:py-7">
                        {children}
                    </main>
                </div>
            </div>
            <Footer />
            <BottomNav tree={tree} viewer={viewer} />
        </div>
    );
}

function Header({ viewer }: { viewer: Viewer }) {
    return (
        <header className="border-b bg-card">
            <div className="flex h-12 items-center justify-between gap-6 px-4">
                <Link to="/" className="-mx-1.5 flex h-11 items-center rounded-sm px-1.5 font-semibold">
                    PADB
                </Link>
                <div className="flex min-w-0 items-center gap-4">
                    {/* Below lg the bottom nav takes its place, in thumb reach */}
                    <nav aria-label="Main" className="hidden gap-1 text-sm lg:flex">
                        <Link to="/parks" className={cn(headerLink, 'py-1')}>
                            Parks
                        </Link>
                        {canEdit(viewer) && (
                            <Link to="/parks/new" className={cn(headerLink, 'py-1')}>
                                New Park
                            </Link>
                        )}
                        {canReview(viewer) && (
                            <Link to="/review" className={cn(headerLink, 'py-1')}>
                                Review
                            </Link>
                        )}
                    </nav>
                    <Account viewer={viewer} />
                </div>
            </div>
        </header>
    );
}

/** A way to sign in; or, signed in, an avatar opening a menu of who they are, their settings once onboarded, and signing out. */
function Account({ viewer }: { viewer: Viewer }) {
    const router = useRouter();
    const hydrated = useHydrated();
    if (!viewer) {
        return (
            <Link
                to="/sign-in"
                className={cn(touchTarget, 'rounded-md px-2.5 text-sm font-medium text-primary hover:bg-muted lg:py-1')}
            >
                Sign in
            </Link>
        );
    }
    const avatar = (
        <>
            <Avatar>
                <AvatarFallback aria-hidden="true">{accountInitial(viewer)}</AvatarFallback>
            </Avatar>
            <span className="sr-only">Signed in as {viewer.email}</span>
        </>
    );
    // Only a button once hydrated: pressed before then, it would do nothing. The avatar shows from the start, so the
    // header doesn't shift
    if (!hydrated) return <span className="grid size-11 place-items-center lg:size-9">{avatar}</span>;
    return (
        <DropdownMenu>
            <DropdownMenuTrigger className="grid size-11 place-items-center rounded-full hover:bg-muted data-popup-open:bg-muted lg:size-9">
                {avatar}
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
                <DropdownMenuGroup>
                    <DropdownMenuLabel>
                        {viewer.username && (
                            <span className="block truncate text-sm font-medium text-foreground">
                                {viewer.username}
                            </span>
                        )}
                        <span className="block truncate">{viewer.email}</span>
                    </DropdownMenuLabel>
                </DropdownMenuGroup>
                <DropdownMenuSeparator />
                {viewer.username && (
                    <DropdownMenuItem
                        render={<Link to="/contributors/$username" params={{ username: viewer.username }} />}
                    >
                        <UserIcon aria-hidden="true" />
                        Your profile
                    </DropdownMenuItem>
                )}
                {canEdit(viewer) && (
                    <DropdownMenuItem render={<Link to="/settings" />}>
                        <SettingsIcon aria-hidden="true" />
                        Settings
                    </DropdownMenuItem>
                )}
                <DropdownMenuItem
                    onClick={async () => {
                        await authClient.signOut();
                        await router.invalidate();
                    }}
                >
                    <LogOutIcon aria-hidden="true" />
                    Sign out
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

function Footer() {
    return (
        <footer className="border-t bg-card">
            <div className="flex flex-wrap justify-between gap-4 px-4 py-3 text-xs text-muted-foreground">
                <span>Data ODbL 1.0, code AGPL-3.0.</span>
                {/* See ADR 0011 */}
                <a
                    href={sourceCode.href}
                    className={cn(touchTarget, '-my-3 underline underline-offset-2 hover:text-foreground lg:my-0')}
                >
                    {sourceCode.label}
                </a>
            </div>
        </footer>
    );
}

const bottomNavItem =
    'flex min-h-14 flex-col items-center justify-center gap-0.5 text-xs font-medium text-muted-foreground hover:text-foreground [&.active]:text-primary [&_svg]:size-5';

/** Below `lg`: the main nav at the bottom, with Browse opening the tree full-screen. */
function BottomNav({ tree, viewer }: { tree: React.ReactNode; viewer: Viewer }) {
    const editable = canEdit(viewer);
    const reviews = canReview(viewer);
    const [browsing, setBrowsing] = useState(false);
    const hydrated = useHydrated();
    const href = useRouterState({ select: state => state.location.href });
    // Moving to another page any other way, e.g. Back, which Browse would cover
    // biome-ignore lint/correctness/useExhaustiveDependencies: closes whenever the page changes
    useEffect(() => setBrowsing(false), [href]);
    // Past lg the bottom nav hides and the tree sits beside the sheet, so Browse has nothing to cover
    const nav = useRef<HTMLElement>(null);
    useEffect(() => {
        const observer = new ResizeObserver(([entry]) => entry.contentRect.height === 0 && setBrowsing(false));
        if (nav.current) observer.observe(nav.current);
        return () => observer.disconnect();
    }, []);

    return (
        <nav
            ref={nav}
            aria-label="Main"
            className={cn(
                'fixed inset-x-0 bottom-0 z-30 grid border-t bg-card pb-[env(safe-area-inset-bottom)] lg:hidden',
                reviews ? 'grid-cols-4' : editable ? 'grid-cols-3' : 'grid-cols-2',
            )}
        >
            <Dialog.Root open={browsing} onOpenChange={setBrowsing}>
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && (
                    <Dialog.Trigger className={bottomNavItem}>
                        <ListTreeIcon aria-hidden="true" />
                        Browse
                    </Dialog.Trigger>
                )}
                {/* Kept mounted, so Parks it has loaded stay between visits */}
                <Dialog.Portal keepMounted>
                    <Dialog.Popup className="fixed inset-0 z-50 flex flex-col bg-card pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] data-closed:hidden">
                        <div className="flex items-center justify-between border-b px-4 py-0.5">
                            <Dialog.Title className="text-sm font-semibold">Browse</Dialog.Title>
                            <Dialog.Close
                                aria-label="Close"
                                className="-mr-2 grid size-11 place-items-center rounded-md hover:bg-muted"
                            >
                                <XIcon aria-hidden="true" className="size-5" />
                            </Dialog.Close>
                        </div>
                        {/* Choosing a record closes Browse, even the one already on the sheet, which leaves the address as it is */}
                        {/* biome-ignore lint/a11y/noStaticElementInteractions: only listens for its links' clicks */}
                        {/* biome-ignore lint/a11y/useKeyWithClickEvents: Enter on a link clicks it too */}
                        <div
                            className="min-h-0 flex-1 overflow-y-auto"
                            onClick={event => {
                                // Not when the link opens elsewhere, e.g. a new tab, leaving this page as it is
                                const elsewhere = event.metaKey || event.ctrlKey || event.shiftKey || event.altKey;
                                if (!elsewhere && event.target instanceof Element && event.target.closest('a')) {
                                    setBrowsing(false);
                                }
                            }}
                        >
                            {tree}
                        </div>
                    </Dialog.Popup>
                </Dialog.Portal>
            </Dialog.Root>
            {/* Its own column, so it never moves when Browse arrives */}
            <Link to="/parks" className={cn(bottomNavItem, 'col-start-2')}>
                <LayoutGridIcon aria-hidden="true" />
                Parks
            </Link>
            {editable && (
                <Link to="/parks/new" className={bottomNavItem}>
                    <PlusIcon aria-hidden="true" />
                    New Park
                </Link>
            )}
            {reviews && (
                <Link to="/review" className={bottomNavItem}>
                    <ClipboardCheckIcon aria-hidden="true" />
                    Review
                </Link>
            )}
        </nav>
    );
}
