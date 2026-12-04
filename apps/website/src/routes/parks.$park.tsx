import { createFileRoute, Link, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { api } from '@/lib/api';
import { getMyPendingCount } from '@/lib/my-revisions';
import { parkId } from '@/lib/park';
import { pendingNotice } from '@/lib/revisions';
import { statusLine } from '@/lib/status';
import { canEdit } from '@/lib/viewer';
import { ParkCountry, ParkName } from '@/components/park-editors';
import { ParkAreas, ParkNameHistory, ParkStatusHistory } from '@/components/park-list-editors';
import { Breadcrumbs, Facts, Placeholder, Section } from '@/components/sheet';
import { textLink, touchTarget } from '@/components/text';
import { cn } from 'cn';

const getPark = createServerFn({ method: 'GET' })
    .validator((id: string) => id)
    .handler(async ({ data: id }) => {
        const { data, response } = await api.GET('/v1/parks/{id}', { params: { path: { id } } });
        // A removed Park is gone for good. See ADR 0012
        if (response.status === 404 || response.status === 410) {
            return null;
        }
        if (!data) {
            throw new Error(`The API answered ${response.status} for Park ${id}`);
        }
        return data;
    });

export const Route = createFileRoute('/parks/$park')({
    loader: async ({ params, context: { viewer } }) => {
        const id = parkId(params.park);
        // Only a Contributor can have Revisions awaiting review. See ADR 0013
        const [park, pending] = id
            ? await Promise.all([getPark({ data: id }), canEdit(viewer) ? getMyPendingCount({ data: id }) : 0])
            : [null, 0];
        if (!park) {
            throw notFound();
        }
        return { park, pending };
    },
    head: ({ loaderData }) => ({
        meta: loaderData ? [{ title: `${loaderData.park.name} - Parks & Attractions Database` }] : [],
    }),
    component: ParkPage,
});

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

function ParkPage() {
    const { park, pending } = Route.useLoaderData();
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
        </div>
    );
}
