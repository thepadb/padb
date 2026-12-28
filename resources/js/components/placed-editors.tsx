// Shared inline details editor for Park-placed records with Park and Area facts. See docs/agents/design.md.
import { Form } from '@base-ui/react/form';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Pencil } from '@/components/park-editors';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { SaveButtons } from '@/components/save-buttons';
import { EmptyNote, Facts } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate, useTermsSubmission } from '@/components/terms-gate';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import type { AreaResource } from '@/generated/types';

export function PlacedDetailsEditor({
    action,
    recordLabel,
    area,
    areas,
    version,
    canEdit,
    parkLink,
}: {
    action: string;
    recordLabel: string;
    area: AreaResource | null;
    areas: ReadonlyArray<AreaResource>;
    version: string;
    canEdit: boolean;
    parkLink: ReactNode;
}) {
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [areaId, setAreaId] = useState<string | null>(area?.id ?? null);
    const [baseVersion, setBaseVersion] = useState(version);
    const trigger = useRef<HTMLButtonElement>(null);
    const firstField = useRef<HTMLButtonElement>(null);
    const { submit, errors, processing } = useTermsSubmission(action);

    useEffect(() => {
        if (!data) return;
        setAreaId(draftText(data, 'area') || null);
        setBaseVersion(draftText(data, 'version') ?? version);
        setEditing(true);
    }, [data, version]);

    useEffect(() => {
        if (editing) firstField.current?.focus();
    }, [editing]);

    const open = () => {
        whenAccepted(() => {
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

    const editableArea = canEdit && (areas.length > 0 || area !== null);

    if (!editing) {
        return (
            <div className="space-y-3">
                <Facts
                    facts={[
                        { label: 'Park', value: parkLink },
                        { label: 'Area', value: area ? area.name : <EmptyNote>None</EmptyNote> },
                    ]}
                />
                {editableArea && <Pencil ref={trigger} label="Edit details" expanded={false} onClick={open} />}
            </div>
        );
    }

    return (
        <div className="space-y-4">
            <Facts facts={[{ label: 'Park', value: parkLink }]} />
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
                                area: areaId ?? '',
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
                <Field name="area">
                    <FieldLabel>Area</FieldLabel>
                    <OptionalRecordSelect
                        records={areas}
                        emptyLabel="No Area"
                        value={areaId}
                        onValueChange={setAreaId}
                        triggerRef={firstField}
                    />
                    <FieldError />
                </Field>
                <SaveButtons failure={errors.save} busy={processing} onCancel={close} />
            </Form>
        </div>
    );
}
