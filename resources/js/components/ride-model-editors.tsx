import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { CoasterStatsFields, coasterFacts } from '@/components/coaster-stats';
import { ParkForm, Pencil } from '@/components/park-editors';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { EmptyNote, Facts } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { RideModelResource } from '@/generated/types';
import { manufacturerUrl } from '@/lib/manufacturer';
import {
    type CoasterDraft,
    categories,
    categoryName,
    coasterDraft,
    formatHeightCm,
    groupCoasterFields,
} from '@/lib/ride';

const categoryOptions = categories.map(id => ({ id, name: categoryName(id) }));

export function RideModelStatsFields({
    initialCategory,
    minHeight,
    maxHeight,
    initialCoaster,
    focus,
}: {
    initialCategory: string | null;
    minHeight: string;
    maxHeight: string;
    initialCoaster: CoasterDraft;
    focus?: boolean;
}) {
    const [category, setCategory] = useState(initialCategory);
    const [coaster, setCoaster] = useState(initialCoaster);
    const trigger = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        if (focus) trigger.current?.focus();
    }, [focus]);
    return (
        <div className="space-y-4">
            <input type="hidden" name="category" value={category ?? ''} />
            <Field name="category">
                <FieldLabel>Category</FieldLabel>
                <OptionalRecordSelect
                    records={categoryOptions}
                    emptyLabel="No Category"
                    value={category}
                    onValueChange={setCategory}
                    triggerRef={trigger}
                />
                <FieldError />
            </Field>
            <div className="grid gap-4 sm:grid-cols-2">
                <Field name="min_height_cm">
                    <FieldLabel>Minimum height (cm)</FieldLabel>
                    <Input
                        name="min_height_cm"
                        type="number"
                        inputMode="numeric"
                        min={1}
                        step={1}
                        defaultValue={minHeight}
                    />
                    <FieldError />
                </Field>
                <Field name="max_height_cm">
                    <FieldLabel>Maximum height (cm)</FieldLabel>
                    <Input
                        name="max_height_cm"
                        type="number"
                        inputMode="numeric"
                        min={1}
                        step={1}
                        defaultValue={maxHeight}
                    />
                    <FieldError />
                </Field>
            </div>
            {/* See ADR 0005. */}
            {category === 'coaster' && <CoasterStatsFields value={coaster} onChange={setCoaster} />}
        </div>
    );
}

export function RideModelDetails({
    model,
    version,
    canEdit,
    action,
}: {
    model: RideModelResource;
    version: string;
    canEdit: boolean;
    action: string;
}) {
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [baseVersion, setBaseVersion] = useState(version);
    const editButton = useRef<HTMLButtonElement>(null);
    const close = () => {
        discard();
        setEditing(false);
        requestAnimationFrame(() => editButton.current?.focus());
    };
    const open = () =>
        whenAccepted(() => {
            setBaseVersion(version);
            setEditing(true);
        });
    const maker = {
        label: 'Manufacturer',
        value: (
            <Link href={manufacturerUrl(model.manufacturer)} className={cn(textLink, touchTarget)}>
                {model.manufacturer.name}
            </Link>
        ),
    };
    if (canEdit && (editing || data)) {
        return (
            <div className="space-y-4">
                <Facts facts={[maker]} />
                <ParkForm
                    key={data ? 'restored' : 'edit'}
                    action={action}
                    label="Edit Ride Model details"
                    cancel={close}
                    onSuccess={close}
                    transform={groupCoasterFields}
                >
                    <input type="hidden" name="version" value={draftText(data, 'version') ?? baseVersion} />
                    <RideModelStatsFields
                        initialCategory={data ? draftText(data, 'category') || null : model.category}
                        minHeight={data ? (draftText(data, 'min_height_cm') ?? '') : String(model.min_height_cm ?? '')}
                        maxHeight={data ? (draftText(data, 'max_height_cm') ?? '') : String(model.max_height_cm ?? '')}
                        initialCoaster={coasterDraft(model.coaster, draftText(data, 'coaster'))}
                        focus
                    />
                </ParkForm>
            </div>
        );
    }
    return (
        <div className="space-y-3">
            <Facts
                facts={[
                    maker,
                    {
                        label: 'Category',
                        value: model.category ? categoryName(model.category) : <EmptyNote>None recorded</EmptyNote>,
                    },
                    {
                        label: 'Minimum height',
                        value: formatHeightCm(model.min_height_cm) ?? <EmptyNote>None recorded</EmptyNote>,
                    },
                    {
                        label: 'Maximum height',
                        value: formatHeightCm(model.max_height_cm) ?? <EmptyNote>None recorded</EmptyNote>,
                    },
                    // See ADR 0005.
                    ...(model.category === 'coaster' ? coasterFacts(model.coaster) : []),
                ]}
            />
            {canEdit && <Pencil ref={editButton} label="Edit details" expanded={false} onClick={open} />}
        </div>
    );
}
