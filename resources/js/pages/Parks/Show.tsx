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
import { ParkAreas, ParkNameHistory, ParkOperatorHistory, ParkStatusHistory } from '@/components/park-list-editors';
import { ParkRevisions } from '@/components/park-revisions';
import { Breadcrumbs, EmptyNote, Facts, Placeholder, RecordName, Section, StatusName } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { buttonVariants } from '@/components/ui/button';
import { change_country, change_name, change_status, index as parksIndex } from '@/generated/routes/parks';
import { new_ride } from '@/generated/routes/rides';
import type { ParkShowProps, SharedProps } from '@/generated/types';
import { categoryName, groupRidesByArea, rideUrl } from '@/lib/ride';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function ParkShow({
    park,
    operators,
    rides,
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
    const rideGroups = groupRidesByArea(park.areas, rides);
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
                    ]}
                />
            </Section>
            <ParkAreas {...sections} className={firstColumn} />
            <Section
                title="Rides"
                className={firstColumn}
                action={
                    canEdit && (
                        <Link
                            href={new_ride.url({ park: parkParam })}
                            className={buttonVariants({ size: 'sm', variant: 'outline' })}
                        >
                            Add Ride
                        </Link>
                    )
                }
            >
                {rideGroups.length === 0 ? (
                    <EmptyNote>No Rides yet.</EmptyNote>
                ) : (
                    <div className="space-y-5">
                        {rideGroups.map(group => (
                            <div key={group.area?.id ?? 'unassigned'}>
                                <h3 className="mb-2 text-sm font-medium text-muted-foreground">
                                    {group.area ? group.area.name : 'Unassigned'}
                                </h3>
                                <ul className="divide-y divide-border border-y border-border">
                                    {group.rides.map(ride => (
                                        <li
                                            key={ride.id}
                                            className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2"
                                        >
                                            <Link href={rideUrl(ride)} className={cn(textLink, touchTarget)}>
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
                )}
            </Section>
            <ParkOperatorHistory {...sections} operators={operators} className={firstColumn} />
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
