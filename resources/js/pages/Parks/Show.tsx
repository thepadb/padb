import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import {
    type NameEdit,
    NameEditButton,
    ParkCountryEditor,
    ParkNameEditor,
    useParkStatusEditor,
} from '@/components/park-editors';
import { OperatorHistory, ParkAreas, ParkNameHistory, ParkStatusHistory } from '@/components/park-list-editors';
import { ParkResortEditor } from '@/components/park-resort-editor';
import { ParkRevisions } from '@/components/park-revisions';
import { Breadcrumbs, EmptyNote, Facts, Placeholder, RecordName, Section, StatusName } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button, buttonVariants } from '@/components/ui/button';
import { new_event } from '@/generated/routes/events';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import {
    change_country,
    change_name,
    change_operator_history,
    change_resort,
    change_status,
    index as parksIndex,
} from '@/generated/routes/parks';
import { new_ride } from '@/generated/routes/rides';
import { new_meet_and_greet } from '@/generated/routes/meet_and_greets';
import { new_walk_through } from '@/generated/routes/walk_throughs';
import { new_restaurant } from '@/generated/routes/restaurants';
import { new_shop } from '@/generated/routes/shops';
import { new_show } from '@/generated/routes/shows';
import type { ParkShowProps, SharedProps, ShowSummaryResource } from '@/generated/types';
import { eventUrl, seasonNames } from '@/lib/event';
import { groupByArea } from '@/lib/placed';
import { categoryName, rideUrl } from '@/lib/ride';
import { meet_and_greetUrl, restaurantUrl, shopUrl, showUrl, walk_throughUrl } from '@/lib/simple-placed';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function ParkShow({
    park,
    resort,
    resorts,
    operators,
    rides,
    shows,
    meet_and_greets,
    walk_throughs,
    restaurants,
    shops,
    events,
    version,
    revisions,
    pending_revisions: pending,
}: ParkShowProps) {
    const { props, url } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const parkParam = url.split('?')[0].slice('/parks/'.length);
    const nameAction = change_name.url({ park: parkParam });
    const { data, discard } = useTermsDraft(nameAction);
    const canEdit = viewerCanEdit(props.viewer);
    const [editingName, setEditingName] = useState<NameEdit>(null);
    const [baseVersion, setBaseVersion] = useState(version);
    const nameButton = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        const operation = draftText(data, 'operation');
        if (operation === 'rename' || operation === 'correct') {
            setBaseVersion(draftText(data, 'version') ?? version);
            setEditingName(operation);
        }
    }, [data, version]);
    const closeName = () => {
        discard();
        setEditingName(null);
        nameButton.current?.focus();
    };
    const openName = () => {
        if (editingName) closeName();
        else
            whenAccepted(() => {
                setBaseVersion(version);
                setEditingName('choose');
            });
    };
    const line = statusLine(park.status_history);
    const status = useParkStatusEditor({
        action: change_status.url({ park: parkParam }),
        current: park.status_history.at(-1),
        line,
        version,
        editable: canEdit,
    });
    const sections = { park, parkParam, version, editable: canEdit };
    const rideGroups = groupByArea(park.areas, rides);
    const simpleKinds = [
        { id: 'shows', label: 'Shows', groups: groupByArea(park.areas, shows), url: showUrl },
        {
            id: 'meet-and-greets',
            label: 'Meet & Greets',
            groups: groupByArea(park.areas, meet_and_greets),
            url: meet_and_greetUrl,
        },
        {
            id: 'walk-throughs',
            label: 'Walk-throughs',
            groups: groupByArea(park.areas, walk_throughs),
            url: walk_throughUrl,
        },
    ];
    const diningAndShopping = [
        { id: 'restaurants', label: 'Restaurants', groups: groupByArea(park.areas, restaurants), url: restaurantUrl },
        { id: 'shops', label: 'Shops', groups: groupByArea(park.areas, shops), url: shopUrl },
    ].filter(kind => kind.groups.length > 0);
    const hasAttractions = rideGroups.length > 0 || simpleKinds.some(kind => kind.groups.length > 0);
    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    park.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={park.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={park.name}
                line={line}
                statusAction={status.action}
                statusEditor={status.editor}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={park.name}
                        firstUsed={park.name_history.at(-1)?.first_used ?? null}
                        version={baseVersion}
                        editing={editingName}
                        choose={setEditingName}
                        close={closeName}
                    />
                )}
            </RecordName>
            {pending > 0 && (
                <p role="status" className={cn(firstColumn, 'mb-4 rounded-md bg-muted p-3')}>
                    {pending === 1
                        ? 'Your edit to this Park is awaiting review. Until it’s accepted, only you know about it.'
                        : `Your ${pending} edits to this Park are awaiting review. Until they’re accepted, only you know about them.`}
                </p>
            )}
            <Section title="Details" className={firstColumn}>
                <Facts
                    facts={[
                        {
                            label: 'Country',
                            value: (
                                <ParkCountryEditor
                                    action={change_country.url({ park: parkParam })}
                                    country={park.country}
                                    version={version}
                                    canEdit={canEdit}
                                />
                            ),
                        },
                        ...(resort || (canEdit && resorts.length > 0)
                            ? [
                                  {
                                      label: 'Resort',
                                      value: (
                                          <ParkResortEditor
                                              action={change_resort.url({ park: parkParam })}
                                              resort={resort}
                                              resorts={resorts}
                                              version={version}
                                              editable={canEdit}
                                          />
                                      ),
                                  },
                              ]
                            : []),
                    ]}
                />
            </Section>
            <ParkAreas {...sections} className={firstColumn} />
            <Section
                title="In this Park"
                className={firstColumn}
                action={
                    canEdit && (
                        <DropdownMenu>
                            <DropdownMenuTrigger render={<Button size="sm" variant="outline" />}>
                                Add
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="start">
                                <DropdownMenuItem render={<Link href={new_ride.url({ park: parkParam })} />}>
                                    Ride
                                </DropdownMenuItem>
                                <DropdownMenuItem render={<Link href={new_show.url({ park: parkParam })} />}>
                                    Show
                                </DropdownMenuItem>
                                <DropdownMenuItem render={<Link href={new_meet_and_greet.url({ park: parkParam })} />}>
                                    Meet & Greet
                                </DropdownMenuItem>
                                <DropdownMenuItem render={<Link href={new_walk_through.url({ park: parkParam })} />}>
                                    Walk-through
                                </DropdownMenuItem>
                                <DropdownMenuItem render={<Link href={new_restaurant.url({ park: parkParam })} />}>
                                    Restaurant
                                </DropdownMenuItem>
                                <DropdownMenuItem render={<Link href={new_shop.url({ park: parkParam })} />}>
                                    Shop
                                </DropdownMenuItem>
                            </DropdownMenuContent>
                        </DropdownMenu>
                    )
                }
            >
                {hasAttractions ? (
                    <div className="space-y-8">
                        {rideGroups.length > 0 && (
                            <section aria-labelledby="park-kind-rides">
                                <h3 id="park-kind-rides" className="mb-3 text-base font-semibold">
                                    Rides
                                </h3>
                                <div className="space-y-5">
                                    {rideGroups.map(group => (
                                        <div key={group.area?.id ?? 'unassigned'}>
                                            <h4 className="mb-2 text-sm font-medium text-muted-foreground">
                                                {group.area ? group.area.name : 'Unassigned'}
                                            </h4>
                                            <ul className="divide-y divide-border border-y border-border">
                                                {group.items.map(ride => (
                                                    <li
                                                        key={ride.id}
                                                        className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2"
                                                    >
                                                        <Link
                                                            href={rideUrl(ride)}
                                                            className={cn(textLink, touchTarget)}
                                                        >
                                                            {ride.name}
                                                        </Link>
                                                        <span className={cn('flex items-center gap-2', quietNote)}>
                                                            <span>{categoryName(ride.category)}</span>
                                                            {ride.status && (
                                                                <>
                                                                    <span aria-hidden="true">·</span>
                                                                    <StatusName status={ride.status} />
                                                                </>
                                                            )}
                                                        </span>
                                                    </li>
                                                ))}
                                            </ul>
                                        </div>
                                    ))}
                                </div>
                            </section>
                        )}
                        {simpleKinds.map(
                            kind => kind.groups.length > 0 && <SimplePlacedList key={kind.id} {...kind} />,
                        )}
                    </div>
                ) : (
                    <EmptyNote>Nothing added yet.</EmptyNote>
                )}
            </Section>
            <Section title="Restaurants and Shops" className={firstColumn}>
                {diningAndShopping.length > 0 ? (
                    <div className="space-y-8">
                        {diningAndShopping.map(kind => (
                            <SimplePlacedList key={kind.id} {...kind} />
                        ))}
                    </div>
                ) : (
                    <EmptyNote>No Restaurants or Shops yet.</EmptyNote>
                )}
            </Section>
            <Section
                title="Events"
                className={firstColumn}
                action={
                    canEdit && (
                        <Link
                            className={buttonVariants({ variant: 'outline' })}
                            href={new_event.url({ park: parkParam })}
                        >
                            Add Event
                        </Link>
                    )
                }
            >
                {events.length === 0 ? (
                    <EmptyNote>No Events yet.</EmptyNote>
                ) : (
                    <ul className="grid gap-1">
                        {events.map(event => (
                            <li key={event.id} className="flex flex-wrap items-center gap-x-2">
                                <Link href={eventUrl(event)} className={cn(textLink, touchTarget)}>
                                    {event.name}
                                </Link>
                                <span className={quietNote}>{seasonNames[event.season]}</span>
                            </li>
                        ))}
                    </ul>
                )}
            </Section>
            <OperatorHistory
                version={version}
                editable={canEdit}
                entries={park.operator_history}
                operators={operators}
                action={change_operator_history.url({ park: parkParam })}
                className={firstColumn}
            />
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <ParkStatusHistory {...sections} />
                <ParkNameHistory {...sections} />
            </div>
            <Section title="Revisions" className={firstColumn}>
                <ParkRevisions key={`${park.id}:${version}`} id={park.id} page={revisions} />
            </Section>
        </div>
    );
}

function SimplePlacedList({
    id,
    label,
    groups,
    url,
}: {
    id: string;
    label: string;
    groups: ReturnType<typeof groupByArea<ShowSummaryResource>>;
    url: (item: ShowSummaryResource) => string;
}) {
    return (
        <section aria-labelledby={`park-kind-${id}`}>
            <h3 id={`park-kind-${id}`} className="mb-3 text-base font-semibold">
                {label}
            </h3>
            <div className="space-y-5">
                {groups.map(group => (
                    <div key={group.area?.id ?? 'unassigned'}>
                        <h4 className="mb-2 text-sm font-medium text-muted-foreground">
                            {group.area ? group.area.name : 'Unassigned'}
                        </h4>
                        <ul className="divide-y divide-border border-y border-border">
                            {group.items.map(item => (
                                <li
                                    key={item.id}
                                    className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2"
                                >
                                    <Link href={url(item)} className={cn(textLink, touchTarget)}>
                                        {item.name}
                                    </Link>
                                    {item.status && (
                                        <span className={cn('flex items-center gap-2', quietNote)}>
                                            <StatusName status={item.status} />
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ul>
                    </div>
                ))}
            </div>
        </section>
    );
}
