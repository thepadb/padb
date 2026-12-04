// Review of Revisions, for Trusted Contributors and above: a tab of Pending ones, oldest first, with Reject, and Accept
// and Promote for Moderators and Admins; a tab of recent Accepted ones, with Reject, and Demote for Moderators and
// Admins; and a tab of recent Rejected ones, read only. See ADR 0003, ADR 0012 and ADR 0013
import { createFileRoute, redirect } from '@tanstack/react-router';
import { useState } from 'react';
import { PendingRevisions, RecentRevisions, RejectedRevisions, type ReviewStandings } from '@/components/review-queue';
import { pageHeading } from '@/components/text';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { getAcceptedRevisions, getPendingRevisions, getRejectedRevisions } from '@/lib/review-queue';
import { useStaleList } from '@/lib/use-stale-list';
import { canAccept, canReview } from '@/lib/viewer';

export const Route = createFileRoute('/review')({
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/review' } });
        if (!canReview(viewer)) throw redirect({ to: '/' });
    },
    loader: async () => {
        const [pending, recent, rejected] = await Promise.all([
            getPendingRevisions({ data: undefined }),
            getAcceptedRevisions({ data: undefined }),
            getRejectedRevisions({ data: undefined }),
        ]);
        return { pending, recent, rejected };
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
    const recent = useStaleList(loaded.recent, () => getAcceptedRevisions({ data: undefined }));
    // Rejected likewise, until something is Rejected on either tab
    const rejected = useStaleList(loaded.rejected, () => getRejectedRevisions({ data: undefined }));
    const reviewer = { username: viewer?.username, moderates: canAccept(viewer), standings };
    return (
        <>
            <h1 className={`${pageHeading} mb-6`}>Review</h1>
            {/* Each tab kept mounted, so what was Accepted, Rejected or loaded stays when switching back */}
            <Tabs
                defaultValue="pending"
                onValueChange={value => {
                    if (value === 'recent') recent.refresh();
                    if (value === 'rejected') rejected.refresh();
                }}
            >
                <TabsList aria-label="Revisions to review">
                    <TabsTrigger value="pending">Pending</TabsTrigger>
                    <TabsTrigger value="recent">Recent</TabsTrigger>
                    <TabsTrigger value="rejected">Rejected</TabsTrigger>
                </TabsList>
                <TabsContent value="pending" keepMounted>
                    <PendingRevisions
                        firstPage={loaded.pending}
                        onAccepted={recent.markStale}
                        onRejected={rejected.markStale}
                        {...reviewer}
                    />
                </TabsContent>
                <TabsContent value="recent" keepMounted>
                    <RecentRevisions
                        key={recent.version}
                        firstPage={recent.page}
                        onRejected={rejected.markStale}
                        {...reviewer}
                    />
                </TabsContent>
                <TabsContent value="rejected" keepMounted>
                    <RejectedRevisions key={rejected.version} firstPage={rejected.page} />
                </TabsContent>
            </Tabs>
        </>
    );
}
