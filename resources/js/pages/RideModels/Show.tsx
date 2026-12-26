import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { RideModelDetails } from '@/components/ride-model-editors';
import { RideModelRevisions } from '@/components/ride-model-revisions';
import { type NameEdit, NameEditButton, ParkNameEditor } from '@/components/park-editors';
import { NameHistory } from '@/components/park-list-editors';
import { Breadcrumbs, EmptyNote, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { change_details, change_name, change_name_history, index } from '@/generated/routes/ride_models';
import type { RideModelShowProps, SharedProps } from '@/generated/types';
import { rideUrl } from '@/lib/ride';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const firstColumn = 'xl:col-start-1';

export default function RideModelShow({
    ride_model,
    rides,
    version,
    revisions,
    pending_revisions: pending,
}: RideModelShowProps) {
    const { props } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const route = { ride_model: ride_model.id };
    const nameAction = change_name.url(route);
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
    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="ride_models" href={index.url()} className={cn(textLink, touchTarget)}>
                        Ride Models
                    </Link>,
                    ride_model.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={ride_model.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={ride_model.name}
                line={null}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={ride_model.name}
                        firstUsed={ride_model.name_history.at(-1)?.first_used ?? null}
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
                        ? 'Your edit to this Ride Model is awaiting review. Until it’s accepted, only you know about it.'
                        : `Your ${pending} edits to this Ride Model are awaiting review. Until they’re accepted, only you know about them.`}
                </p>
            )}
            <Section title="Details" className={firstColumn}>
                <RideModelDetails
                    model={ride_model}
                    version={version}
                    canEdit={canEdit}
                    action={change_details.url(route)}
                />
            </Section>
            <Section title="Rides" className={firstColumn}>
                {rides.length === 0 ? (
                    <EmptyNote>No Rides yet.</EmptyNote>
                ) : (
                    <ul className="divide-y divide-border border-y border-border">
                        {rides.map(ride => (
                            <li key={ride.id}>
                                <Link href={rideUrl(ride)} className={cn(textLink, touchTarget)}>
                                    {ride.name}
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </Section>
            <NameHistory
                entries={ride_model.name_history}
                recordType="Ride Model"
                action={change_name_history.url(route)}
                editable={canEdit}
                version={version}
                className={firstColumn}
            />
            <Section title="Revisions" className={firstColumn}>
                <RideModelRevisions key={`${ride_model.id}:${version}`} id={ride_model.id} page={revisions} />
            </Section>
        </div>
    );
}
