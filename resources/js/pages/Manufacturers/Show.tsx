import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { ManufacturerRevisions } from '@/components/manufacturer-revisions';
import { type NameEdit, NameEditButton, ParkCountryEditor, ParkNameEditor } from '@/components/park-editors';
import { NameHistory } from '@/components/park-list-editors';
import { Breadcrumbs, EmptyNote, Facts, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { change_country, change_name, change_name_history, index } from '@/generated/routes/manufacturers';
import { new_ride_model } from '@/generated/routes/ride_models';
import type { ManufacturerShowProps, SharedProps } from '@/generated/types';
import { rideUrl } from '@/lib/ride';
import { rideModelUrl } from '@/lib/ride-model';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const firstColumn = 'xl:col-start-1';

export default function ManufacturerShow({
    manufacturer,
    ride_models,
    rides,
    version,
    revisions,
    pending_revisions: pending,
}: ManufacturerShowProps) {
    const { props } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const route = { manufacturer: manufacturer.id };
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
                    <Link key="manufacturers" href={index.url()} className={cn(textLink, touchTarget)}>
                        Manufacturers
                    </Link>,
                    manufacturer.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={manufacturer.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={manufacturer.name}
                line={null}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={manufacturer.name}
                        firstUsed={manufacturer.name_history.at(-1)?.first_used ?? null}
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
                        ? 'Your edit to this Manufacturer is awaiting review. Until it’s accepted, only you know about it.'
                        : `Your ${pending} edits to this Manufacturer are awaiting review. Until they’re accepted, only you know about them.`}
                </p>
            )}
            <Section title="Details" className={firstColumn}>
                <Facts
                    facts={[
                        {
                            label: 'Country',
                            value: (
                                <ParkCountryEditor
                                    action={change_country.url(route)}
                                    country={manufacturer.country}
                                    version={version}
                                    canEdit={canEdit}
                                    clearable
                                />
                            ),
                        },
                    ]}
                />
            </Section>
            <Section title="Ride Models" className={firstColumn}>
                {ride_models.length === 0 ? (
                    <EmptyNote>No Ride Models yet.</EmptyNote>
                ) : (
                    <ul className="divide-y divide-border border-y border-border">
                        {ride_models.map(model => (
                            <li key={model.id}>
                                <Link href={rideModelUrl(model)} className={cn(textLink, touchTarget)}>
                                    {model.name}
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
                {canEdit && (
                    <Link
                        href={new_ride_model.url({ query: { manufacturer: manufacturer.id } })}
                        className={cn(textLink, touchTarget)}
                    >
                        Add Ride Model
                    </Link>
                )}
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
                entries={manufacturer.name_history}
                recordType="Manufacturer"
                action={change_name_history.url(route)}
                editable={canEdit}
                version={version}
                className={firstColumn}
            />
            <Section title="Revisions" className={firstColumn}>
                <ManufacturerRevisions key={`${manufacturer.id}:${version}`} id={manufacturer.id} page={revisions} />
            </Section>
        </div>
    );
}
