import { createRootRoute, HeadContent, Link, Outlet, redirect, Scripts } from '@tanstack/react-router';
import { cn } from 'cn';
import { BrowseTree, BrowseTreePages, getTreeParks } from '@/components/browse-tree';
import { Shell } from '@/components/shell';
import { TermsGateProvider } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { getViewer } from '@/lib/session';
import { needsTerms } from '@/lib/viewer';
import appCss from '@/styles.css?url';

/** Pages someone signed in can see before onboarding: onboarding itself, and the terms it asks them to accept. */
const pathsBeforeOnboarding = ['/welcome', '/terms'];

export const Route = createRootRoute({
    head: () => ({
        meta: [
            { charSet: 'utf-8' },
            { name: 'viewport', content: 'width=device-width, initial-scale=1' },
            { title: 'Parks & Attractions Database' },
        ],
        links: [{ rel: 'stylesheet', href: appCss }],
    }),
    // On every navigation, so signing in or out shows at once
    beforeLoad: async ({ location }) => {
        const viewer = await getViewer();
        // Signed in but not yet onboarded: choose a username first, then come back. See ADR 0013
        if (viewer && viewer.username === null && !pathsBeforeOnboarding.includes(location.pathname)) {
            throw redirect({ to: '/welcome', search: { redirect: location.href } });
        }
        return { viewer };
    },
    // The tree's open levels arrive with the page, fetched once; the tree keeps what it loads after that itself
    loader: async () => ({ treeParks: await getTreeParks({ data: undefined }) }),
    staleTime: Number.POSITIVE_INFINITY,
    component: RootDocument,
    notFoundComponent: NotFound,
});

function RootDocument() {
    const { treeParks } = Route.useLoaderData();
    const { viewer } = Route.useRouteContext();
    return (
        <html lang="en-GB">
            <head>
                <HeadContent />
            </head>
            <body>
                <BrowseTreePages firstPage={treeParks}>
                    <TermsGateProvider outdated={needsTerms(viewer)}>
                        <Shell tree={<BrowseTree />} viewer={viewer}>
                            <Outlet />
                        </Shell>
                    </TermsGateProvider>
                </BrowseTreePages>
                <Scripts />
            </body>
        </html>
    );
}

function NotFound() {
    return (
        <>
            <h1 className={pageHeading}>Not found</h1>
            <p className="mt-2 text-muted-foreground">There is nothing at this address. The link may be wrong.</p>
            <p className="mt-6">
                <Link to="/" className={cn(textLink, touchTarget)}>
                    Go to the home page
                </Link>
            </p>
        </>
    );
}
