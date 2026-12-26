import { Form } from '@base-ui/react/form';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Pencil } from '@/components/park-editors';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { SaveButtons } from '@/components/save-buttons';
import { EmptyNote, Facts } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate, useTermsSubmission } from '@/components/terms-gate';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { AreaResource, OwnerResource } from '@/generated/types';
import { ownerLabels, ownerValue } from '@/lib/owner';

export function PlacedDetailsEditor({
    action,
    recordLabel,
    area,
    areas,
    version,
    canEdit,
    owner,
    ownerChoices,
    ownerLabel,
    ownerLink,
}: {
    action: string;
    recordLabel: string;
    area: AreaResource | null;
    areas: ReadonlyArray<AreaResource>;
    version: string;
    canEdit: boolean;
    owner: OwnerResource;
    ownerChoices?: Array<OwnerResource>;
    ownerLabel: string;
    ownerLink: ReactNode;
}) {
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [areaId, setAreaId] = useState<string | null>(area?.id ?? null);
    const initialOwner = ownerValue(owner);
    const [selectedOwner, setSelectedOwner] = useState(initialOwner);
    const [baseVersion, setBaseVersion] = useState(version);
    const trigger = useRef<HTMLButtonElement>(null);
    const firstField = useRef<HTMLButtonElement>(null);
    const { submit, errors, processing } = useTermsSubmission(action);

    useEffect(() => {
        if (!data) return;
        setSelectedOwner(draftText(data, 'owner') ?? initialOwner);
        setAreaId(draftText(data, 'area') || null);
        setBaseVersion(draftText(data, 'version') ?? version);
        setEditing(true);
    }, [data, initialOwner, version]);

    useEffect(() => {
        if (editing) firstField.current?.focus();
    }, [editing]);

    const open = () => {
        whenAccepted(() => {
            setSelectedOwner(initialOwner);
            setAreaId(area?.id ?? null);
            setBaseVersion(version);
            setEditing(true);
        });
    };

    const close = () => {
        discard();
        setEditing(false);
        requestAnimationFrame(() => trigger.current?.focus());
    };

    const canChangeOwner = !!ownerChoices?.length;
    const showArea = owner.type === 'park';
    const showAreaField = showArea && selectedOwner === initialOwner;
    const ownerItems =
        ownerChoices?.map(choice => ({
            value: ownerValue(choice),
            label: `${choice.name} (${ownerLabels[choice.type]})`,
        })) ?? [];

    if (!editing) {
        return (
            <div className="space-y-3">
                <Facts
                    facts={[
                        { label: ownerLabel, value: ownerLink },
                        ...(showArea ? [{ label: 'Area', value: area ? area.name : <EmptyNote>None</EmptyNote> }] : []),
                    ]}
                />
                {canEdit && (canChangeOwner || areas.length > 0 || area !== null) && (
                    <Pencil ref={trigger} label="Edit details" expanded={false} onClick={open} />
                )}
            </div>
        );
    }

    return (
        <div className="space-y-4">
            {!canChangeOwner && <Facts facts={[{ label: ownerLabel, value: ownerLink }]} />}
            <Form
                aria-label={`Edit ${recordLabel} details`}
                errors={errors}
                noValidate
                className="max-w-md space-y-4"
                onSubmit={event => {
                    event.preventDefault();
                    if (processing) return;
                    whenAccepted(() =>
                        submit(
                            {
                                ...(canChangeOwner ? { owner: selectedOwner } : {}),
                                ...(showAreaField ? { area: areaId ?? '' } : {}),
                                version: baseVersion,
                            },
                            {
                                onSuccess: () => {
                                    discard();
                                    setEditing(false);
                                    requestAnimationFrame(() => trigger.current?.focus());
                                },
                            },
                        ),
                    );
                }}
            >
                {canChangeOwner && (
                    <Field name="owner">
                        <FieldLabel>Owner</FieldLabel>
                        <Select
                            items={ownerItems}
                            value={selectedOwner}
                            onValueChange={next => {
                                if (!next) return;
                                setSelectedOwner(next);
                                setAreaId(next === initialOwner ? (area?.id ?? null) : null);
                            }}
                        >
                            <SelectTrigger ref={firstField}>
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent alignItemWithTrigger={false}>
                                {ownerItems.map(item => (
                                    <SelectItem key={item.value} value={item.value}>
                                        {item.label}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                        <FieldError />
                    </Field>
                )}
                {showAreaField && (
                    <Field name="area">
                        <FieldLabel>Area</FieldLabel>
                        <OptionalRecordSelect
                            records={areas}
                            emptyLabel="No Area"
                            value={areaId}
                            onValueChange={setAreaId}
                            triggerRef={canChangeOwner ? undefined : firstField}
                        />
                        <FieldError />
                    </Field>
                )}
                <SaveButtons failure={errors.save} busy={processing} onCancel={close} />
            </Form>
        </div>
    );
}
