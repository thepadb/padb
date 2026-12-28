import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { OperatorRevisions } from '@/components/operator-revisions';
import { type NameEdit, NameEditButton, ParkCountryEditor, ParkNameEditor } from '@/components/park-editors';
import { NameHistory } from '@/components/park-list-editors';
import {
    Breadcrumbs,
    EmptyNote,
    dataTable,
    Facts,
    PartialDate,
    Placeholder,
    RecordName,
    Section,
} from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { change_country, change_name, change_name_history, index } from '@/generated/routes/operators';
import type { OperatorShowProps, SharedProps } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const firstColumn = 'xl:col-start-1';

export default function OperatorShow({
    operator,
    parks,
    version,
    revisions,
    pending_revisions: pending,
}: OperatorShowProps) {
    const { props } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const route = { operator: operator.id };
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
                    <Link key="operators" href={index.url()} className={cn(textLink, touchTarget)}>
                        Operators
                    </Link>,
                    operator.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={operator.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={operator.name}
                line={null}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={operator.name}
                        firstUsed={operator.name_history.at(-1)?.first_used ?? null}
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
                        ? 'Your edit to this Operator is awaiting review. Until it’s accepted, only you know about it.'
                        : `Your ${pending} edits to this Operator are awaiting review. Until they’re accepted, only you know about them.`}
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
                                    country={operator.country}
                                    version={version}
                                    canEdit={canEdit}
                                    clearable
                                />
                            ),
                        },
                    ]}
                />
            </Section>
            <Section title="Parks" className={firstColumn}>
                {parks.length === 0 ? (
                    <EmptyNote>No Parks yet.</EmptyNote>
                ) : (
                    <table className={dataTable}>
                        <thead>
                            <tr>
                                <th>Park</th>
                                <th>From</th>
                                <th>Until</th>
                            </tr>
                        </thead>
                        <tbody>
                            {parks.map((park, position) => (
                                // biome-ignore lint/suspicious/noArrayIndexKey: a Park can be run more than once
                                <tr key={position}>
                                    <td>
                                        <Link href={parkUrl(park)} className={cn(textLink, touchTarget)}>
                                            {park.name}
                                        </Link>
                                    </td>
                                    <td>
                                        <PartialDate value={park.from} />
                                    </td>
                                    <td>{park.current ? 'Present' : <PartialDate value={park.until} />}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </Section>
            <NameHistory
                entries={operator.name_history}
                recordType="Operator"
                action={change_name_history.url(route)}
                editable={canEdit}
                version={version}
                className={firstColumn}
            />
            <Section title="Revisions" className={firstColumn}>
                <OperatorRevisions key={`${operator.id}:${version}`} id={operator.id} page={revisions} />
            </Section>
        </div>
    );
}
