// A Contributor's public profile: their username, when they joined, their role if it's above Contributor, and their
// Revisions, newest first, each linking to its record. Moderators and Admins also see whether they're banned, and may
// ban or unban them, who last changed their role, and whether they're in review, and may promote or Demote them; Admins
// may change their role. See ADR 0013, ADR 0014 and docs/agents/design.md
import { createFileRoute, notFound, useRouter } from '@tanstack/react-router';
import { BanControls } from '@/components/ban-controls';
import { NotFound } from '@/components/not-found';
import { ReviewStandingControls } from '@/components/review-standing-controls';
import { RevisionList } from '@/components/revision-list';
import { RoleControls } from '@/components/role-controls';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { getContributorProfile, getContributorRevisions } from '@/lib/contributor-profile';
import { joinedOn, roleTitle } from '@/lib/contributors';
import { getModeration } from '@/lib/moderation';
import { canAccept } from '@/lib/viewer';

export const Route = createFileRoute('/contributors/$username')({
    loader: async ({ params: { username }, context: { viewer } }) => {
        const [contributor, revisions, moderation] = await Promise.all([
            getContributorProfile({ data: username }),
            getContributorRevisions({ data: { username } }),
            // Only Moderators and Admins may see an account's moderation, so nobody else asks. See ADR 0013 and ADR 0014
            canAccept(viewer) ? getModeration({ data: username }) : null,
        ]);
        if (!contributor) throw notFound();
        return { contributor, revisions, moderation };
    },
    head: ({ loaderData }) => ({
        meta: loaderData ? [{ title: `${loaderData.contributor.username} - Parks & Attractions Database` }] : [],
    }),
    component: ProfilePage,
    notFoundComponent: NotFound,
});

function ProfilePage() {
    const { contributor, revisions, moderation } = Route.useLoaderData();
    const router = useRouter();
    const { viewer } = Route.useRouteContext();
    // Never their own, as on the review page
    const own = viewer?.username?.toLowerCase() === contributor.username.toLowerCase();
    const role = roleTitle(contributor.role);
    return (
        <>
            <h1 className={`${pageHeading} break-words`}>{contributor.username}</h1>
            <p className={`${quietNote} mt-1 mb-8`}>
                {role && <span className="font-medium text-foreground">{role}. </span>}
                <time dateTime={contributor.created_at}>{joinedOn(contributor.created_at)}</time>
            </p>
            {moderation && (
                <Section title="Moderation">
                    <div className="grid gap-6">
                        <BanControls
                            username={contributor.username}
                            moderation={moderation}
                            onChanged={() => router.invalidate()}
                        />
                        <RoleControls
                            username={contributor.username}
                            role={contributor.role}
                            moderation={moderation}
                            onChanged={() => router.invalidate()}
                        />
                        <ReviewStandingControls
                            username={contributor.username}
                            inReview={moderation.in_review}
                            changes={!own}
                            onChanged={() => router.invalidate()}
                        />
                    </div>
                </Section>
            )}
            <RevisionList
                firstPage={revisions}
                fetchPage={after => getContributorRevisions({ data: { username: contributor.username, after } })}
                leading="record"
            />
        </>
    );
}
