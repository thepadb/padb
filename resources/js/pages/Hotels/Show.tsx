import { usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { OwnedBusinesses } from '@/components/owned-businesses';
import { useEffect, useRef, useState } from 'react';
import { HotelRevisions } from '@/components/hotel-revisions';
import { type NameEdit, NameEditButton, ParkNameEditor, useParkStatusEditor } from '@/components/park-editors';
import { NameHistory, StatusHistory } from '@/components/park-list-editors';
import { RemoveHotel } from '@/components/remove-hotel';
import { ResortBreadcrumb } from '@/components/resort-breadcrumb';
import { Breadcrumbs, Placeholder, RecordName, Section } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { change_name, change_name_history, change_status, change_status_history } from '@/generated/routes/hotels';
import type { HotelShowProps, SharedProps } from '@/generated/types';
import { new_hotel_restaurant } from '@/generated/routes/restaurants';
import { new_hotel_shop } from '@/generated/routes/shops';
import { statusLine } from '@/lib/status';
import { canEdit as viewerCanEdit } from '@/lib/viewer';

const firstColumn = 'xl:col-start-1';

export default function HotelShow({
    hotel,
    businesses,
    resort,
    version,
    revisions,
    removal_revision,
    pending_revisions: pending,
}: HotelShowProps) {
    const { props, url } = usePage<SharedProps>();
    const { whenAccepted } = useTermsGate();
    const route = { hotel: url.split('?')[0].slice('/hotels/'.length) };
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
    const line = statusLine(hotel.status_history);
    const status = useParkStatusEditor({
        action: change_status.url(route),
        current: hotel.status_history.at(-1),
        line,
        version,
        editable,
    });
    const history = { version, editable, className: firstColumn };

    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[<ResortBreadcrumb key={resort.id} resort={resort} />, hotel.name]}
            </Breadcrumbs>
            <Placeholder
                name={hotel.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={hotel.name}
                line={line}
                statusAction={status.action}
                statusEditor={status.editor}
                className={cn(firstColumn, 'mt-4 mb-8')}
                action={editable && <NameEditButton editing={editingName} open={openName} button={nameButton} />}
            >
                {editable && editingName && (
                    <ParkNameEditor
                        action={nameAction}
                        name={hotel.name}
                        firstUsed={hotel.name_history.at(-1)?.first_used ?? null}
                        version={baseVersion}
                        editing={editingName}
                        choose={setEditingName}
                        close={closeName}
                    />
                )}
            </RecordName>
            <p role="status" hidden={pending === 0} className={cn(firstColumn, 'mb-4 rounded-md bg-muted p-3')}>
                {pending === 1
                    ? 'Your edit to this Hotel is awaiting review. Until it’s accepted, only you know about it.'
                    : pending > 1
                      ? `Your ${pending} edits to this Hotel are awaiting review. Until they’re accepted, only you know about them.`
                      : null}
            </p>
            <OwnedBusinesses
                businesses={businesses}
                newRestaurant={editable ? new_hotel_restaurant.url({ hotel: hotel.id }) : undefined}
                newShop={editable ? new_hotel_shop.url({ hotel: hotel.id }) : undefined}
                className={firstColumn}
            />
            <StatusHistory {...history} entries={hotel.status_history} action={change_status_history.url(route)} />
            <NameHistory
                {...history}
                entries={hotel.name_history}
                action={change_name_history.url(route)}
                recordType="Hotel"
            />
            <Section title="Revisions" className={firstColumn}>
                <HotelRevisions key={`${hotel.id}:${version}`} id={hotel.id} page={revisions} />
            </Section>
            {removal_revision && (
                <Section title="Moderation" className={firstColumn}>
                    <RemoveHotel revision={removal_revision} />
                </Section>
            )}
        </div>
    );
}
