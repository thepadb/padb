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
import { ParkAreas, ParkNameHistory, ParkStatusHistory } from '@/components/park-list-editors';
import { ParkRevisions } from '@/components/park-revisions';
import { Breadcrumbs, Facts, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { change_country, change_name, change_status, index as parksIndex } from '@/generated/routes/parks';
import type { ParkShowProps, SharedProps } from '@/generated/types';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function ParkShow({ park, version, revisions, pending_revisions: pending }: ParkShowProps) {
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
