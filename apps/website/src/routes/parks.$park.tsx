import { createFileRoute, Link, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { setResponseStatus } from '@tanstack/react-start/server';
import { api } from '@/lib/api';
import { getMyPendingCount } from '@/lib/my-revisions';
import { parkId } from '@/lib/park';
import { getParkRevisions } from '@/lib/park-revisions';
import { pendingNotice } from '@/lib/revisions';
import { statusLine } from '@/lib/status';
import { canEdit } from '@/lib/viewer';
import { NotFound, Removed } from '@/components/not-found';
import { ParkCountry, ParkName } from '@/components/park-editors';
import { ParkAreas, ParkNameHistory, ParkStatusHistory } from '@/components/park-list-editors';
import { RevisionList } from '@/components/revision-list';
import { Breadcrumbs, Facts, Placeholder, Section } from '@/components/sheet';
import { textLink, touchTarget } from '@/components/text';
import { cn } from 'cn';

/** The Park `id`; when it was Removed, if it has been; or null if there has never been one. See ADR 0012 */
const getPark = createServerFn({ method: 'GET' })
    .validator((id: string) => id)
    .handler(async ({ data: id }) => {
        const { data, error, response } = await api.GET('/v1/parks/{id}', { params: { path: { id } } });
        if (response.status === 404) {
            return null;
        }
        if (response.status === 410 && error && 'removed_at' in error) {
            // Answered as the API does, so crawlers drop it
            setResponseStatus(410);
            return { removedAt: error.removed_at };
        }
        if (!data) {
            throw new Error(`The API answered ${response.status} for Park ${id}`);
        }
        return { park: data };
    });

export const Route = createFileRoute('/parks/$park')({
    loader: async ({ params, context: { viewer } }) => {
        const id = parkId(params.park);
        // Only a Contributor can have Revisions awaiting review. See ADR 0013
        const [found, pending, revisions] = id
            ? await Promise.all([
                  getPark({ data: id }),
                  canEdit(viewer) ? getMyPendingCount({ data: id }) : 0,
                  getParkRevisions({ data: { id } }),
              ])
            : [null, 0, null];
        if (found && 'removedAt' in found) {
            throw notFound({ data: { removedAt: found.removedAt } });
        }
        if (!found) {
            throw notFound();
        }
        return { park: found.park, pending, revisions };
    },
    head: ({ loaderData }) => ({
        meta: loaderData ? [{ title: `${loaderData.park.name} - Parks & Attractions Database` }] : [],
    }),
    component: ParkPage,
    notFoundComponent: ({ data }) => {
        const removedAt = (data as { removedAt?: string } | undefined)?.removedAt;
        return removedAt ? <Removed what="Park" removedAt={removedAt} /> : <NotFound />;
    },
});

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

function ParkPage() {
    const { park, pending, revisions } = Route.useLoaderData();
    const editable = canEdit(Route.useRouteContext().viewer);
    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="parks" to="/parks" className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    park.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={park.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <ParkName
                park={park}
                line={statusLine(park.status_history)}
                editable={editable}
                className={cn(firstColumn, 'mt-4 mb-8')}
            />
            {/* Always there, so a save that adds to it is announced */}
            <p
                role="status"
                className={cn(
                    firstColumn,
                    '-mt-4 mb-8 rounded-md bg-secondary p-3 text-sm text-secondary-foreground empty:hidden',
                )}
            >
                {pendingNotice(pending)}
            </p>
            <Section title="Details" className={firstColumn}>
                {/* Coordinates join Country once the API has them, in a spec of their own */}
                <Facts facts={[{ label: 'Country', value: <ParkCountry park={park} editable={editable} /> }]} />
            </Section>
            <ParkAreas park={park} editable={editable} className={firstColumn} />
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <ParkStatusHistory park={park} editable={editable} />
                <ParkNameHistory park={park} editable={editable} />
            </div>
            <RevisionList
                firstPage={revisions}
                fetchPage={after => getParkRevisions({ data: { id: park.id, after } })}
                leading="author"
                className={firstColumn}
            />
        </div>
    );
}
