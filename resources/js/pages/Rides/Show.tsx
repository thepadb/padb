import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { type NameEdit, NameEditButton, ParkNameEditor, useParkStatusEditor } from '@/components/park-editors';
import { NameHistory, StatusHistory } from '@/components/park-list-editors';
import { RideDetailsEditor } from '@/components/ride-editors';
import { RideRevisions } from '@/components/ride-revisions';
import { SeasonalMarker, SeasonalOccurrences } from '@/components/seasonal';
import { Breadcrumbs, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { index as parksIndex } from '@/generated/routes/parks';
import {
    change_details,
    change_name,
    change_name_history,
    change_status,
    change_status_history,
} from '@/generated/routes/rides';
import type { RideShowProps, SharedProps } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function RideShow({
    ride,
    areas,
    manufacturers,
    ride_models,
    version,
    revisions,
    pending_revisions: pending,
}: RideShowProps) {
    const { props } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const nameAction = change_name.url({ ride: ride.id });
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

    const line = statusLine(ride.status_history);
    const status = useParkStatusEditor({
        action: change_status.url({ ride: ride.id }),
        current: ride.status_history.at(-1),
        line,
        version,
        editable: canEdit,
    });

    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    <Link key="park" href={parkUrl(ride.park)} className={cn(textLink, touchTarget)}>
                        {ride.park.name}
                    </Link>,
                    ride.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={ride.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={ride.name}
                line={line}
                statusAction={status.action}
                statusEditor={status.editor}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                <SeasonalMarker seasonal={ride.seasonal} />
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={ride.name}
                        firstUsed={ride.name_history.at(-1)?.first_used ?? null}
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
                        ? 'Your edit to this Ride is awaiting review. Until it’s accepted, only you know about it.'
                        : `Your ${pending} edits to this Ride are awaiting review. Until they’re accepted, only you know about them.`}
                </p>
            )}
            <Section title="Details" className={firstColumn}>
                <RideDetailsEditor
                    action={change_details.url({ ride: ride.id })}
                    ride={ride}
                    areas={areas}
                    manufacturers={manufacturers}
                    rideModels={ride_models}
                    version={version}
                    canEdit={canEdit}
                    parkLink={
                        <Link href={parkUrl(ride.park)} className={cn(textLink, touchTarget)}>
                            {ride.park.name}
                        </Link>
                    }
                />
            </Section>
            <SeasonalOccurrences occurrences={ride.occurrences} className={firstColumn} />
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <StatusHistory
                    entries={ride.status_history}
                    action={change_status_history.url({ ride: ride.id })}
                    version={version}
                    editable={canEdit}
                />
                <NameHistory
                    entries={ride.name_history}
                    recordType="Ride"
                    action={change_name_history.url({ ride: ride.id })}
                    version={version}
                    editable={canEdit}
                />
            </div>
            <Section title="Revisions" className={firstColumn}>
                <RideRevisions key={`${ride.id}:${version}`} id={ride.id} page={revisions} />
            </Section>
        </div>
    );
}
