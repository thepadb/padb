// Review of Pending Revisions, for Trusted Contributors and above: a tab of them, oldest first, with Accept and Promote
// for Moderators and Admins. See ADR 0012 and ADR 0013
import { createFileRoute, redirect } from '@tanstack/react-router';
import { PendingRevisions } from '@/components/review-queue';
import { pageHeading } from '@/components/text';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { getPendingRevisions } from '@/lib/review-queue';
import { canAccept, canReview } from '@/lib/viewer';

export const Route = createFileRoute('/review')({
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/review' } });
        if (!canReview(viewer)) throw redirect({ to: '/' });
    },
    loader: () => getPendingRevisions({ data: undefined }),
    head: () => ({ meta: [{ title: 'Review - Parks & Attractions Database' }] }),
    component: ReviewPage,
});

function ReviewPage() {
    const firstPage = Route.useLoaderData();
    const { viewer } = Route.useRouteContext();
    return (
        <>
            <h1 className={`${pageHeading} mb-6`}>Review</h1>
            <Tabs defaultValue="pending">
                <TabsList aria-label="Revisions to review">
                    <TabsTrigger value="pending">Pending</TabsTrigger>
                </TabsList>
                <TabsContent value="pending">
                    <PendingRevisions firstPage={firstPage} username={viewer?.username} moderates={canAccept(viewer)} />
                </TabsContent>
            </Tabs>
        </>
    );
}
