// Review of Revisions, for Trusted Contributors and above: a tab of Pending ones, oldest first, with Reject, and Accept
// and Promote for Moderators and Admins; and a tab of recent Accepted ones, with Reject, and Demote for
// Moderators and Admins. See ADR 0012 and ADR 0013
import { createFileRoute, redirect } from '@tanstack/react-router';
import { useState } from 'react';
import { PendingRevisions, RecentRevisions, type ReviewStandings } from '@/components/review-queue';
import { pageHeading } from '@/components/text';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { getAcceptedRevisions, getPendingRevisions } from '@/lib/review-queue';
import { canAccept, canReview } from '@/lib/viewer';

export const Route = createFileRoute('/review')({
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/review' } });
        if (!canReview(viewer)) throw redirect({ to: '/' });
    },
    loader: async () => {
        const [pending, recent] = await Promise.all([
            getPendingRevisions({ data: undefined }),
            getAcceptedRevisions({ data: undefined }),
        ]);
        return { pending, recent };
    },
    head: () => ({ meta: [{ title: 'Review - Parks & Attractions Database' }] }),
    component: ReviewPage,
});

function ReviewPage() {
    const loaded = Route.useLoaderData();
    const { viewer } = Route.useRouteContext();
    const [inReview, setInReview] = useState<ReadonlyMap<string, boolean>>(new Map());
    const standings: ReviewStandings = {
        inReview,
        set: (username, now) => setInReview(before => new Map(before).set(username, now)),
    };
    // Recent as first loaded, until something is Accepted from Pending; opening Recent then loads it afresh, as a new
    // list, so what was just Accepted can be Rejected there
    const [recent, setRecent] = useState({ page: loaded.recent, version: 0 });
    const [recentStale, setRecentStale] = useState(false);
    const reviewer = { username: viewer?.username, moderates: canAccept(viewer), standings };
    return (
        <>
            <h1 className={`${pageHeading} mb-6`}>Review</h1>
            {/* Each tab kept mounted, so what was Accepted, Rejected or loaded stays when switching back */}
            <Tabs
                defaultValue="pending"
                onValueChange={async value => {
                    if (value !== 'recent' || !recentStale) return;
                    const page = await getAcceptedRevisions({ data: undefined }).catch(() => null);
                    // Left as it was if it can't be had, to be tried again next time Recent is opened
                    if (!page) return;
                    setRecentStale(false);
                    setRecent(before => ({ page, version: before.version + 1 }));
                }}
            >
                <TabsList aria-label="Revisions to review">
                    <TabsTrigger value="pending">Pending</TabsTrigger>
                    <TabsTrigger value="recent">Recent</TabsTrigger>
                </TabsList>
                <TabsContent value="pending" keepMounted>
                    <PendingRevisions
                        firstPage={loaded.pending}
                        onAccepted={() => setRecentStale(true)}
                        {...reviewer}
                    />
                </TabsContent>
                <TabsContent value="recent" keepMounted>
                    <RecentRevisions key={recent.version} firstPage={recent.page} {...reviewer} />
                </TabsContent>
            </Tabs>
        </>
    );
}
