// Ride form fields and inline details editor. See ADR 0004 and docs/agents/design.md.
import { Form } from '@base-ui/react/form';
import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { type RefObject, useEffect, useRef, useState } from 'react';
import { Pencil } from '@/components/park-editors';
import { SaveButtons } from '@/components/save-buttons';
import { EmptyNote, Facts } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate, useTermsSubmission } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { AreaResource, Category, ManufacturerRefResource, RideResource } from '@/generated/types';
import { manufacturerUrl } from '@/lib/manufacturer';
import { categories, categoryNames, formatHeightCm } from '@/lib/ride';

const categoryItems = categories.map(value => ({ value, label: categoryNames[value] }));

export function CategorySelect({
    value,
    onValueChange,
    name,
    defaultValue,
}: {
    value?: Category | null;
    onValueChange?: (value: Category | null) => void;
    name?: string;
    defaultValue?: Category | null;
}) {
    return (
        <Select
            items={categoryItems}
            value={value}
            defaultValue={defaultValue}
            onValueChange={onValueChange}
            name={name}
        >
            <SelectTrigger>
                <SelectValue placeholder="Choose a Category" />
            </SelectTrigger>
            <SelectContent alignItemWithTrigger={false}>
                {categoryItems.map(item => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

export function OptionalRecordSelect({
    records,
    emptyLabel,
    value,
    onValueChange,
    triggerRef,
}: {
    records: ReadonlyArray<{ id: string; name: string }>;
    emptyLabel: string;
    value: string | null;
    onValueChange: (value: string | null) => void;
    triggerRef?: RefObject<HTMLButtonElement | null>;
}) {
    const items = [
        { value: '', label: emptyLabel },
        ...records.map(record => ({ value: record.id, label: record.name })),
    ];
    return (
        <Select items={items} value={value ?? ''} onValueChange={next => onValueChange(next || null)}>
            <SelectTrigger ref={triggerRef}>
                <SelectValue placeholder={emptyLabel} />
            </SelectTrigger>
            <SelectContent alignItemWithTrigger={false}>
                {items.map(item => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

export function RideDetailsEditor({
    action,
    ride,
    areas,
    manufacturers,
    version,
    canEdit,
    parkLink,
    categoryLabel,
}: {
    action: string;
    ride: RideResource;
    areas: ReadonlyArray<AreaResource>;
    manufacturers: ReadonlyArray<ManufacturerRefResource>;
    version: string;
    canEdit: boolean;
    parkLink: React.ReactNode;
    categoryLabel: string;
}) {
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const { submit, errors, setErrors, processing } = useTermsSubmission(action);
    const [editing, setEditing] = useState(false);
    const [areaId, setAreaId] = useState<string | null>(ride.area?.id ?? null);
    const [manufacturerId, setManufacturerId] = useState<string | null>(ride.manufacturer?.id ?? null);
    const [minHeight, setMinHeight] = useState(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
    const [maxHeight, setMaxHeight] = useState(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
    const [baseVersion, setBaseVersion] = useState(version);
    const editButton = useRef<HTMLButtonElement>(null);
    const areaTrigger = useRef<HTMLButtonElement>(null);
    const manufacturerTrigger = useRef<HTMLButtonElement>(null);
    const minHeightInput = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (!data) return;
        setAreaId(draftText(data, 'area') || null);
        setManufacturerId(draftText(data, 'manufacturer') || null);
        setMinHeight(draftText(data, 'min_height_cm') ?? '');
        setMaxHeight(draftText(data, 'max_height_cm') ?? '');
        setBaseVersion(draftText(data, 'version') ?? version);
        setEditing(true);
    }, [data, version]);

    useEffect(() => {
        if (!editing) {
            setAreaId(ride.area?.id ?? null);
            setManufacturerId(ride.manufacturer?.id ?? null);
            setMinHeight(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
            setMaxHeight(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
            setBaseVersion(version);
        }
    }, [editing, ride.area?.id, ride.manufacturer?.id, ride.min_height_cm, ride.max_height_cm, version]);

    const close = () => {
        discard();
        setErrors({});
        setEditing(false);
        requestAnimationFrame(() => editButton.current?.focus());
    };

    const open = () => {
        if (editing) close();
        else
            whenAccepted(() => {
                setErrors({});
                setAreaId(ride.area?.id ?? null);
                setManufacturerId(ride.manufacturer?.id ?? null);
                setMinHeight(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
                setMaxHeight(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
                setBaseVersion(version);
                setEditing(true);
                requestAnimationFrame(() =>
                    (areaTrigger.current ?? manufacturerTrigger.current ?? minHeightInput.current)?.focus(),
                );
            });
    };

    const facts = [
        { label: 'Park', value: parkLink },
        { label: 'Category', value: categoryLabel },
        {
            label: 'Area',
            value: ride.area ? ride.area.name : <EmptyNote>Not assigned to an Area</EmptyNote>,
        },
        {
            label: 'Manufacturer',
            value: ride.manufacturer ? (
                <Link href={manufacturerUrl(ride.manufacturer)} className={cn(textLink, touchTarget)}>
                    {ride.manufacturer.name}
                </Link>
            ) : (
                <EmptyNote>None recorded</EmptyNote>
            ),
        },
        {
            label: 'Minimum height',
            value: formatHeightCm(ride.min_height_cm) ?? <EmptyNote>None recorded</EmptyNote>,
        },
        {
            label: 'Maximum height',
            value: formatHeightCm(ride.max_height_cm) ?? <EmptyNote>None recorded</EmptyNote>,
        },
    ];

    if (!editing) {
        return (
            <div className="space-y-3">
                <Facts facts={facts} />
                {canEdit && <Pencil ref={editButton} label="Edit details" expanded={false} onClick={open} />}
            </div>
        );
    }

    return (
        <div className="space-y-4">
            <Facts facts={facts.slice(0, 2)} />
            <Form
                aria-label="Edit Ride details"
                errors={errors}
                noValidate
                className="space-y-4"
                onSubmit={event => {
                    event.preventDefault();
                    if (processing) return;
                    whenAccepted(() =>
                        submit(
                            {
                                area: areaId ?? '',
                                manufacturer: manufacturerId ?? '',
                                min_height_cm: minHeight.trim(),
                                max_height_cm: maxHeight.trim(),
                                version: baseVersion,
                            },
                            {
                                onSuccess: () => {
                                    discard();
                                    setEditing(false);
                                    requestAnimationFrame(() => editButton.current?.focus());
                                },
                            },
                        ),
                    );
                }}
            >
                {areas.length > 0 && (
                    <Field name="area">
                        <FieldLabel>Area</FieldLabel>
                        <OptionalRecordSelect
                            records={areas}
                            emptyLabel="No Area"
                            value={areaId}
                            onValueChange={setAreaId}
                            triggerRef={areaTrigger}
                        />
                        <FieldError />
                    </Field>
                )}
                <Field name="manufacturer">
                    <FieldLabel>Manufacturer</FieldLabel>
                    {ride.manufacturer && (
                        <p className="text-sm text-muted-foreground">
                            Currently <del>{ride.manufacturer.name}</del>
                        </p>
                    )}
                    <OptionalRecordSelect
                        records={manufacturers}
                        emptyLabel="No Manufacturer"
                        value={manufacturerId}
                        onValueChange={setManufacturerId}
                        triggerRef={manufacturerTrigger}
                    />
                    <FieldError />
                </Field>
                <div className="grid gap-4 sm:grid-cols-2">
                    <Field name="min_height_cm">
                        <FieldLabel>Minimum height (cm)</FieldLabel>
                        <Input
                            ref={minHeightInput}
                            type="number"
                            inputMode="numeric"
                            min={1}
                            step={1}
                            value={minHeight}
                            onChange={event => setMinHeight(event.target.value)}
                        />
                        <FieldError />
                    </Field>
                    <Field name="max_height_cm">
                        <FieldLabel>Maximum height (cm)</FieldLabel>
                        <Input
                            type="number"
                            inputMode="numeric"
                            min={1}
                            step={1}
                            value={maxHeight}
                            onChange={event => setMaxHeight(event.target.value)}
                        />
                        <FieldError />
                    </Field>
                </div>
                {errors.save && (
                    <p role="alert" className="text-sm text-destructive">
                        {errors.save}
                    </p>
                )}
                <SaveButtons busy={processing} onCancel={close} />
            </Form>
        </div>
    );
}
