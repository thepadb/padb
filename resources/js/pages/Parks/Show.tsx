import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { type NameEdit, NameEditButton, ParkCountryEditor, ParkNameEditor } from '@/components/park-editors';
import { ParkRevisions } from '@/components/park-revisions';
import {
    Breadcrumbs,
    EmptyNote,
    Facts,
    HistoryTable,
    Placeholder,
    RecordName,
    Section,
    StatusName,
} from '@/components/sheet';
import { compactText, textLink, touchTarget } from '@/components/text';
import { change_country, change_name, index as parksIndex } from '@/generated/routes/parks';
import type { ParkShowProps, SharedProps } from '@/generated/types';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function ParkShow({ park, version, revisions }: ParkShowProps) {
    const { props, url } = usePage<SharedProps>();
    const canEdit = viewerCanEdit(props.viewer);
    const [editingName, setEditingName] = useState<NameEdit>(null);
    const [baseVersion, setBaseVersion] = useState(version);
    const nameButton = useRef<HTMLButtonElement>(null);
    const closeName = () => {
        setEditingName(null);
        nameButton.current?.focus();
    };
    const openName = () => {
        if (editingName) closeName();
        else {
            setBaseVersion(version);
            setEditingName('choose');
        }
    };
    const parkParam = url.split('?')[0].slice('/parks/'.length);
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
                line={statusLine(park.status_history)}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={change_name.url({ park: parkParam })}
                        name={park.name}
                        firstUsed={park.name_history.at(-1)?.first_used ?? null}
                        version={baseVersion}
                        editing={editingName}
                        choose={setEditingName}
                        close={closeName}
                    />
                )}
            </RecordName>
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
            <Section title="Areas" count={park.areas.length} className={firstColumn}>
                {park.areas.length === 0 ? (
                    <EmptyNote>No Areas yet.</EmptyNote>
                ) : (
                    <ul className="flex flex-wrap gap-1.5">
                        {park.areas.map(area => (
                            <li key={area.id} className={cn(compactText, 'rounded-md border bg-muted px-2 py-0.5')}>
                                {area.name}
                            </li>
                        ))}
                    </ul>
                )}
            </Section>
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <Section title="Status History">
                    <HistoryTable
                        headings={['Status', 'From']}
                        rows={park.status_history.map(entry => [
                            <StatusName key={entry.status} status={entry.status} />,
                            entry.began,
                        ])}
                        empty="No Status History yet."
                    />
                </Section>
                <Section title="Name History">
                    <HistoryTable
                        headings={['Name', 'First used']}
                        rows={park.name_history.map(entry => [entry.name, entry.first_used])}
                        empty="No Name History yet."
                    />
                </Section>
            </div>
            <Section title="Revisions" className={firstColumn}>
                <ParkRevisions key={`${park.id}:${version}`} id={park.id} page={revisions} />
            </Section>
        </div>
    );
}
