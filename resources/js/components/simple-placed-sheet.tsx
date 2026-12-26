import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { type NameEdit, NameEditButton, ParkNameEditor, useParkStatusEditor } from '@/components/park-editors';
import { NameHistory, StatusHistory } from '@/components/park-list-editors';
import { PlacedDetailsEditor } from '@/components/placed-editors';
import { SeasonalMarker, SeasonalOccurrences } from '@/components/seasonal';
import { Breadcrumbs, Placeholder, RecordName, Section } from '@/components/sheet';
import { RevisionList } from '@/components/revision-list';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { index as parksIndex } from '@/generated/routes/parks';
import type { OwnerResource, SharedProps, ShowShowProps } from '@/generated/types';
import { ownerLabels, ownerUrl } from '@/lib/owner';
import type { SimplePlacedActions } from '@/lib/simple-placed';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export function SimplePlacedSheet({
    show,
    areas,
    version,
    revisions,
    pending_revisions: pending,
    actions,
    ownerChoices,
}: Pick<ShowShowProps, 'areas' | 'version' | 'revisions' | 'pending_revisions'> & {
    show: ShowShowProps['show'] | (Omit<ShowShowProps['show'], 'park'> & { owner: OwnerResource });
    actions: SimplePlacedActions;
    ownerChoices?: Array<OwnerResource>;
}) {
    const { props } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const nameAction = actions.changeName;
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

    const line = statusLine(show.status_history);
    const owner = 'owner' in show ? show.owner : { ...show.park, type: 'park' as const };
    const status = useParkStatusEditor({
        action: actions.changeStatus,
        current: show.status_history.at(-1),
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
                    <Link key="owner" href={ownerUrl(owner)} className={cn(textLink, touchTarget)}>
                        {owner.name}
                    </Link>,
                    show.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={show.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={show.name}
                line={line}
                statusAction={status.action}
                statusEditor={status.editor}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={canEdit && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                <SeasonalMarker seasonal={show.seasonal} />
                {canEdit && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={show.name}
                        firstUsed={show.name_history.at(-1)?.first_used ?? null}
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
                        ? `Your edit to this ${actions.label} is awaiting review. Until it’s accepted, only you know about it.`
                        : `Your ${pending} edits to this ${actions.label} are awaiting review. Until they’re accepted, only you know about them.`}
                </p>
            )}
            <Section title="Details" className={firstColumn}>
                <PlacedDetailsEditor
                    action={actions.changeDetails}
                    recordLabel={actions.label}
                    area={show.area}
                    areas={areas}
                    version={version}
                    canEdit={canEdit}
                    owner={owner}
                    ownerChoices={ownerChoices}
                    ownerLink={
                        <Link href={ownerUrl(owner)} className={cn(textLink, touchTarget)}>
                            {owner.name}
                        </Link>
                    }
                    ownerLabel={ownerLabels[owner.type]}
                />
            </Section>
            <SeasonalOccurrences occurrences={show.occurrences} className={firstColumn} />
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <StatusHistory
                    entries={show.status_history}
                    action={actions.changeStatusHistory}
                    version={version}
                    editable={canEdit}
                />
                <NameHistory
                    entries={show.name_history}
                    recordType={actions.label}
                    action={actions.changeNameHistory}
                    version={version}
                    editable={canEdit}
                />
            </div>
            <Section title="Revisions" className={firstColumn}>
                <RevisionList
                    key={`${show.id}:${version}`}
                    page={revisions}
                    endpoint={actions.revisions}
                    leading="author"
                />
            </Section>
        </div>
    );
}
