import { Dialog } from '@base-ui/react/dialog';
import { Link, router, usePage } from '@inertiajs/react';
import { cn } from 'cn';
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
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { BrowseTree, BrowseTreePages } from '@/components/browse-tree';
import { TermsGateProvider } from '@/components/terms-gate';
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
import { show as contributor } from '@/generated/routes/contributors';
import { show as data } from '@/generated/routes/data';
import { index as destinationsIndex } from '@/generated/routes/destinations';
import { show as home } from '@/generated/routes/home';
import { index as manufacturersIndex } from '@/generated/routes/manufacturers';
import { index as operatorsIndex } from '@/generated/routes/operators';
import { index as parksIndex, new_park as newPark } from '@/generated/routes/parks';
import { show as review } from '@/generated/routes/review';
import { index as rideModelsIndex } from '@/generated/routes/ride_models';
import { show as settings } from '@/generated/routes/settings';
import type { SharedProps } from '@/generated/types';
import { accountInitial } from '@/lib/account-initial';
import { sourceCodeLink } from '@/lib/source-code';
import { useHydrated } from '@/lib/use-hydrated';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const sourceCode = sourceCodeLink(import.meta.env.VITE_COMMIT_SHA);
const headerLink =
    'rounded-md px-2.5 py-1 hover:bg-muted aria-[current=page]:bg-secondary aria-[current=page]:text-secondary-foreground';
const bottomNavItem =
    'flex min-h-14 flex-col items-center justify-center gap-0.5 text-xs font-medium text-muted-foreground hover:text-foreground aria-[current=page]:text-primary [&_svg]:size-5';

export function Shell({ children }: { children: ReactNode }) {
    const page = usePage<SharedProps>();
    const current = (path: string) => (page.url.split(/[?#]/, 1)[0] === path ? ('page' as const) : undefined);
    const parks = current(parksIndex.url());
    const creating = current(newPark.url());
    const canEdit = viewerCanEdit(page.props.viewer);
    const canReview = !!page.props.viewer?.can_review;
    const reviewing = current(review.url());
    return (
        <BrowseTreePages codes={page.props.tree}>
            <div className="grid min-h-dvh grid-cols-[minmax(0,1fr)] grid-rows-[auto_1fr_auto] pb-[calc(3.5rem+1px+env(safe-area-inset-bottom))] lg:pb-0">
                <a
                    href="#content"
                    className="sr-only rounded-md bg-card px-3 py-2 font-medium text-primary focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:flex focus:min-h-11 focus:items-center lg:focus:min-h-0"
                >
                    Skip to content
                </a>
                <header className="border-b bg-card">
                    <div className="flex h-12 items-center justify-between gap-6 px-4">
                        <Link
                            href={home.url()}
                            className="-mx-1.5 flex h-11 items-center rounded-sm px-1.5 font-semibold"
                        >
                            PADB
                        </Link>
                        <div className="flex min-w-0 items-center gap-4">
                            <nav aria-label="Main" className="hidden gap-1 text-sm lg:flex">
                                <Link href={parksIndex.url()} className={headerLink} aria-current={parks}>
                                    Parks
                                </Link>
                                <Link
                                    href={destinationsIndex.url()}
                                    className={headerLink}
                                    aria-current={current(destinationsIndex.url())}
                                >
                                    Destinations
                                </Link>
                                <Link
                                    href={manufacturersIndex.url()}
                                    className={headerLink}
                                    aria-current={current(manufacturersIndex.url())}
                                >
                                    Manufacturers
                                </Link>
                                <Link
                                    href={operatorsIndex.url()}
                                    className={headerLink}
                                    aria-current={current(operatorsIndex.url())}
                                >
                                    Operators
                                </Link>
                                <Link
                                    href={rideModelsIndex.url()}
                                    className={headerLink}
                                    aria-current={current(rideModelsIndex.url())}
                                >
                                    Ride Models
                                </Link>
                                {canEdit && (
                                    <Link href={newPark.url()} className={headerLink} aria-current={creating}>
                                        New Park
                                    </Link>
                                )}
                                {canReview && (
                                    <Link href={review.url()} className={headerLink} aria-current={reviewing}>
                                        Review
                                    </Link>
                                )}
                            </nav>
                            <Account viewer={page.props.viewer} path={page.url} />
                        </div>
                    </div>
                </header>
                <div className="lg:grid lg:grid-cols-[17rem_minmax(0,1fr)]">
                    <aside className="relative hidden min-h-64 border-r lg:block">
                        <div className="absolute inset-0">
                            <div className="sticky top-0 h-full max-h-dvh overflow-y-auto">
                                <BrowseTree />
                            </div>
                        </div>
                    </aside>
                    <div className="min-w-0 p-2 sm:p-4">
                        <main
                            id="content"
                            tabIndex={-1}
                            className="rounded-lg border bg-card px-4 py-5 sm:px-8 sm:py-7"
                        >
                            <TermsGateProvider key={page.url.split('#')[0]}>{children}</TermsGateProvider>
                        </main>
                    </div>
                </div>
                <footer className="border-t bg-card">
                    <div className="flex flex-wrap justify-between gap-4 px-4 py-3 text-xs text-muted-foreground">
                        <span>Data ODbL 1.0, code AGPL-3.0.</span>
                        <div className="flex flex-wrap gap-x-4">
                            <Link
                                href={data.url()}
                                className={cn(
                                    touchTarget,
                                    '-my-3 underline underline-offset-2 hover:text-foreground lg:my-0',
                                )}
                            >
                                Data
                            </Link>
                            <a
                                href={sourceCode.href}
                                className={cn(
                                    touchTarget,
                                    '-my-3 underline underline-offset-2 hover:text-foreground lg:my-0',
                                )}
                            >
                                {sourceCode.label}
                            </a>
                        </div>
                    </div>
                </footer>
                <BottomNav
                    parks={parks}
                    creating={creating}
                    canEdit={canEdit}
                    reviewing={canReview ? (reviewing ?? false) : undefined}
                />
            </div>
        </BrowseTreePages>
    );
}

function Account({ viewer, path }: { viewer: SharedProps['viewer']; path: string }) {
    const hydrated = useHydrated();
    if (!viewer) {
        const href =
            path.startsWith('/sign-in') || path === '/'
                ? '/sign-in'
                : `/sign-in?${new URLSearchParams({ redirect: path })}`;
        return (
            <Link
                href={href}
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
                        <span className="block truncate text-popover-foreground">{viewer.email}</span>
                    </DropdownMenuLabel>
                </DropdownMenuGroup>
                <DropdownMenuSeparator />
                {viewer.username && (
                    <>
                        <DropdownMenuItem render={<Link href={contributor.url({ username: viewer.username })} />}>
                            <UserIcon aria-hidden="true" /> Your profile
                        </DropdownMenuItem>
                        <DropdownMenuItem render={<Link href={settings.url()} />}>
                            <SettingsIcon aria-hidden="true" /> Settings
                        </DropdownMenuItem>
                    </>
                )}
                <DropdownMenuItem onClick={() => router.post('/sign-out')}>
                    <LogOutIcon aria-hidden="true" /> Sign out
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

function BottomNav({
    parks,
    creating,
    canEdit,
    reviewing,
}: {
    parks?: 'page';
    creating?: 'page';
    canEdit: boolean;
    reviewing?: 'page' | false;
}) {
    const [browsing, setBrowsing] = useState(false);
    const hydrated = useHydrated();
    const { url } = usePage();
    // biome-ignore lint/correctness/useExhaustiveDependencies: closes whenever the page changes
    useEffect(() => setBrowsing(false), [url]);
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
                reviewing === undefined ? (canEdit ? 'grid-cols-3' : 'grid-cols-2') : 'grid-cols-4',
            )}
        >
            <Dialog.Root open={browsing} onOpenChange={setBrowsing}>
                {hydrated && (
                    <Dialog.Trigger className={bottomNavItem}>
                        <ListTreeIcon aria-hidden="true" />
                        Browse
                    </Dialog.Trigger>
                )}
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
                        <div className="min-h-0 flex-1 overflow-y-auto">
                            <Link
                                href={destinationsIndex.url()}
                                className={cn(touchTarget, 'flex border-b px-4 text-sm font-medium text-primary')}
                                onClick={() => setBrowsing(false)}
                            >
                                Destinations
                            </Link>
                            <Link
                                href={manufacturersIndex.url()}
                                className={cn(touchTarget, 'flex border-b px-4 text-sm font-medium text-primary')}
                                onClick={() => setBrowsing(false)}
                            >
                                Manufacturers
                            </Link>
                            <Link
                                href={operatorsIndex.url()}
                                className={cn(touchTarget, 'flex border-b px-4 text-sm font-medium text-primary')}
                                onClick={() => setBrowsing(false)}
                            >
                                Operators
                            </Link>
                            <Link
                                href={rideModelsIndex.url()}
                                className={cn(touchTarget, 'flex border-b px-4 text-sm font-medium text-primary')}
                                onClick={() => setBrowsing(false)}
                            >
                                Ride Models
                            </Link>
                            <BrowseTree onSelect={() => setBrowsing(false)} />
                        </div>
                    </Dialog.Popup>
                </Dialog.Portal>
            </Dialog.Root>
            <Link href={parksIndex.url()} className={cn(bottomNavItem, 'col-start-2')} aria-current={parks}>
                <LayoutGridIcon aria-hidden="true" />
                Parks
            </Link>
            {canEdit && (
                <Link href={newPark.url()} className={bottomNavItem} aria-current={creating}>
                    <PlusIcon aria-hidden="true" />
                    New Park
                </Link>
            )}
            {reviewing !== undefined && (
                <Link href={review.url()} className={bottomNavItem} aria-current={reviewing || undefined}>
                    <ClipboardCheckIcon aria-hidden="true" />
                    Review
                </Link>
            )}
        </nav>
    );
}
