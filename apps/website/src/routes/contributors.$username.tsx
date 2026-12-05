// A Contributor's public profile: their username, when they joined, their role if it's above Contributor, and their
// Revisions, newest first, each linking to its record. See ADR 0013, ADR 0014 and docs/agents/design.md
import { createFileRoute, notFound } from '@tanstack/react-router';
import { NotFound } from '@/components/not-found';
import { RevisionList } from '@/components/revision-list';
import { pageHeading, quietNote } from '@/components/text';
import { getContributorProfile, getContributorRevisions } from '@/lib/contributor-profile';
import { joinedOn, roleTitle } from '@/lib/contributors';

export const Route = createFileRoute('/contributors/$username')({
    loader: async ({ params: { username } }) => {
        const [contributor, revisions] = await Promise.all([
            getContributorProfile({ data: username }),
            getContributorRevisions({ data: { username } }),
        ]);
        if (!contributor) throw notFound();
        return { contributor, revisions };
    },
    head: ({ loaderData }) => ({
        meta: loaderData ? [{ title: `${loaderData.contributor.username} - Parks & Attractions Database` }] : [],
    }),
    component: ProfilePage,
    notFoundComponent: NotFound,
});

function ProfilePage() {
    const { contributor, revisions } = Route.useLoaderData();
    const role = roleTitle(contributor.role);
    return (
        <>
            <h1 className={`${pageHeading} break-words`}>{contributor.username}</h1>
            <p className={`${quietNote} mt-1 mb-8`}>
                {role && <span className="font-medium text-foreground">{role}. </span>}
                <time dateTime={contributor.created_at}>{joinedOn(contributor.created_at)}</time>
            </p>
            <RevisionList
                firstPage={revisions}
                fetchPage={after => getContributorRevisions({ data: { username: contributor.username, after } })}
                leading="record"
            />
        </>
    );
}
