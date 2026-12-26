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
import { NameHistory, OperatorHistory, StatusHistory } from '@/components/park-list-editors';
import { ResortRevisions } from '@/components/resort-revisions';
import { Breadcrumbs, EmptyNote, Facts, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { new_district } from '@/generated/routes/districts';
import { new_hotel } from '@/generated/routes/hotels';
import { index as parksIndex } from '@/generated/routes/parks';
import {
    change_country,
    change_name,
    change_name_history,
    change_operator_history,
    change_status,
    change_status_history,
} from '@/generated/routes/resorts';
import type { ResortShowProps, SharedProps } from '@/generated/types';
import { districtUrl } from '@/lib/district';
import { hotelUrl } from '@/lib/hotel';
import { parkUrl } from '@/lib/park';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const firstColumn = 'xl:col-start-1';

export default function ResortShow({
    resort,
    parks,
    hotels,
    districts,
    version,
    revisions,
    pending_revisions: pending,
    operators,
}: ResortShowProps) {
    const { props, url } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const route = { resort: url.split('?')[0].slice('/resorts/'.length) };
    const nameAction = change_name.url(route);
    const { data, discard } = useTermsDraft(nameAction);
    const editable = viewerCanEdit(props.viewer);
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
    const line = statusLine(resort.status_history);
    const status = useParkStatusEditor({
        action: change_status.url(route),
        current: resort.status_history.at(-1),
        line,
        version,
        editable,
    });
    const history = { version, editable, className: firstColumn };

    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    resort.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={resort.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={resort.name}
                line={line}
                statusAction={status.action}
                statusEditor={status.editor}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={editable && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {editable && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={resort.name}
                        firstUsed={resort.name_history.at(-1)?.first_used ?? null}
                        version={baseVersion}
                        editing={editingName}
                        choose={setEditingName}
                        close={closeName}
                    />
                )}
            </RecordName>
            <p role="status" hidden={pending === 0} className={cn(firstColumn, 'mb-4 rounded-md bg-muted p-3')}>
                {pending === 1
                    ? 'Your edit to this Resort is awaiting review. Until it’s accepted, only you know about it.'
                    : pending > 1
                      ? `Your ${pending} edits to this Resort are awaiting review. Until they’re accepted, only you know about them.`
                      : null}
            </p>
            <Section title="Details" className={firstColumn}>
                <Facts
                    facts={[
                        {
                            label: 'Country',
                            value: (
                                <ParkCountryEditor
                                    action={change_country.url(route)}
                                    country={resort.country}
                                    version={version}
                                    canEdit={editable}
                                />
                            ),
                        },
                    ]}
                />
            </Section>
            <Section title="Parks" count={parks.length} className={firstColumn}>
                {parks.length ? (
                    <ul aria-label="Parks in this Resort">
                        {parks.map(park => (
                            <li key={park.id}>
                                <Link href={parkUrl(park)} className={cn(textLink, touchTarget)}>
                                    {park.name}
                                </Link>
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyNote>No Parks yet.</EmptyNote>
                )}
            </Section>
            <Section
                title="Hotels"
                count={hotels.length}
                className={firstColumn}
                action={
                    editable && (
                        <Link href={new_hotel.url(route)} className={cn(textLink, touchTarget)}>
                            Add a Hotel
                        </Link>
                    )
                }
            >
                {hotels.length ? (
                    <ul aria-label="Hotels in this Resort">
                        {hotels.map(hotel => (
                            <li key={hotel.id}>
                                <Link href={hotelUrl(hotel)} className={cn(textLink, touchTarget)}>
                                    {hotel.name}
                                </Link>
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyNote>No Hotels yet.</EmptyNote>
                )}
            </Section>
            <Section
                title="Districts"
                count={districts.length}
                className={firstColumn}
                action={
                    editable && (
                        <Link href={new_district.url(route)} className={cn(textLink, touchTarget)}>
                            Add a District
                        </Link>
                    )
                }
            >
                {districts.length ? (
                    <ul aria-label="Districts in this Resort">
                        {districts.map(district => (
                            <li key={district.id}>
                                <Link href={districtUrl(district)} className={cn(textLink, touchTarget)}>
                                    {district.name}
                                </Link>
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyNote>No Districts yet.</EmptyNote>
                )}
            </Section>
            <OperatorHistory
                {...history}
                entries={resort.operator_history}
                operators={operators}
                action={change_operator_history.url(route)}
            />
            <StatusHistory {...history} entries={resort.status_history} action={change_status_history.url(route)} />
            <NameHistory
                {...history}
                entries={resort.name_history}
                action={change_name_history.url(route)}
                recordType="Resort"
            />
            <Section title="Revisions" className={firstColumn}>
                <ResortRevisions key={`${resort.id}:${version}`} id={resort.id} page={revisions} />
            </Section>
        </div>
    );
}
