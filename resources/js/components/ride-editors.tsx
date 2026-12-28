// Ride form fields and inline details editor. See ADR 0004 and docs/agents/design.md.
import { Form } from '@base-ui/react/form';
import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { type ComponentProps, type RefObject, useEffect, useRef, useState } from 'react';
import { CoasterStatsFields, coasterFacts } from '@/components/coaster-stats';
import { Pencil } from '@/components/park-editors';
import { SaveButtons } from '@/components/save-buttons';
import { EmptyNote, Facts } from '@/components/sheet';
import { draftText, useTermsDraft, useTermsGate, useTermsSubmission } from '@/components/terms-gate';
import { textLink, touchTarget } from '@/components/text';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { AreaResource, Category, ManufacturerRefResource, RideModelOption, RideResource } from '@/generated/types';
import { manufacturerUrl } from '@/lib/manufacturer';
import {
    categories,
    categoryName,
    categoryNames,
    coasterDraft,
    copyRideModelStats,
    formatHeightCm,
    rideUrl,
} from '@/lib/ride';
import { rideModelUrl } from '@/lib/ride-model';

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

export function RideModelField({
    models,
    manufacturerId,
    value,
    onValueChange,
}: {
    models: ReadonlyArray<RideModelOption>;
    manufacturerId: string | null;
    value: string | null;
    onValueChange: (value: string | null) => void;
}) {
    const records = manufacturerId
        ? models.filter(model => model.manufacturer.id === manufacturerId)
        : models.map(model => ({ id: model.id, name: `${model.name} (${model.manufacturer.name})` }));
    return (
        <Field name="ride_model">
            <FieldLabel>Ride Model</FieldLabel>
            <OptionalRecordSelect
                records={records}
                emptyLabel="No Ride Model"
                value={value}
                onValueChange={onValueChange}
            />
            <FieldError />
        </Field>
    );
}

// See ADR 0004.
export function RelocatedFromField(props: Pick<ComponentProps<typeof Input>, 'defaultValue' | 'value' | 'onChange'>) {
    return (
        <Field name="relocated_from">
            <FieldLabel>Relocated from</FieldLabel>
            <Input name="relocated_from" {...props} />
            <FieldDescription>
                Paste the earlier Ride’s page link. Leave blank if this Ride was not relocated.
            </FieldDescription>
            <FieldError />
        </Field>
    );
}

export function RideDetailsEditor({
    action,
    ride,
    areas,
    manufacturers,
    rideModels,
    version,
    canEdit,
    parkLink,
}: {
    action: string;
    ride: RideResource;
    areas: ReadonlyArray<AreaResource>;
    manufacturers: ReadonlyArray<ManufacturerRefResource>;
    rideModels: ReadonlyArray<RideModelOption>;
    version: string;
    canEdit: boolean;
    parkLink: React.ReactNode;
}) {
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const { submit, errors, setErrors, processing } = useTermsSubmission(action);
    const [editing, setEditing] = useState(false);
    const [areaId, setAreaId] = useState<string | null>(ride.area?.id ?? null);
    const [manufacturerId, setManufacturerId] = useState<string | null>(ride.manufacturer?.id ?? null);
    const [modelId, setModelId] = useState<string | null>(ride.ride_model?.id ?? null);
    const [relocatedFrom, setRelocatedFrom] = useState(ride.relocated_from?.id ?? '');
    const [minHeight, setMinHeight] = useState(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
    const [maxHeight, setMaxHeight] = useState(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
    const [coaster, setCoaster] = useState(() => coasterDraft(ride.coaster));
    const [baseVersion, setBaseVersion] = useState(version);
    const editButton = useRef<HTMLButtonElement>(null);
    const areaTrigger = useRef<HTMLButtonElement>(null);
    const manufacturerTrigger = useRef<HTMLButtonElement>(null);
    const minHeightInput = useRef<HTMLInputElement>(null);

    useEffect(() => {
        if (!data) return;
        setAreaId(draftText(data, 'area') || null);
        setManufacturerId(draftText(data, 'manufacturer') || null);
        setModelId(draftText(data, 'ride_model') || null);
        setRelocatedFrom(draftText(data, 'relocated_from') ?? '');
        setMinHeight(draftText(data, 'min_height_cm') ?? '');
        setMaxHeight(draftText(data, 'max_height_cm') ?? '');
        setCoaster(coasterDraft(undefined, draftText(data, 'coaster')));
        setBaseVersion(draftText(data, 'version') ?? version);
        setEditing(true);
    }, [data, version]);

    useEffect(() => {
        if (!editing) {
            setAreaId(ride.area?.id ?? null);
            setManufacturerId(ride.manufacturer?.id ?? null);
            setModelId(ride.ride_model?.id ?? null);
            setRelocatedFrom(ride.relocated_from?.id ?? '');
            setMinHeight(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
            setMaxHeight(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
            setBaseVersion(version);
        }
    }, [
        editing,
        ride.area?.id,
        ride.manufacturer?.id,
        ride.ride_model?.id,
        ride.relocated_from?.id,
        ride.min_height_cm,
        ride.max_height_cm,
        version,
    ]);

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
                setModelId(ride.ride_model?.id ?? null);
                setRelocatedFrom(ride.relocated_from?.id ?? '');
                setMinHeight(ride.min_height_cm === null ? '' : String(ride.min_height_cm));
                setMaxHeight(ride.max_height_cm === null ? '' : String(ride.max_height_cm));
                setCoaster(coasterDraft(ride.coaster));
                setBaseVersion(version);
                setEditing(true);
                requestAnimationFrame(() =>
                    (areaTrigger.current ?? manufacturerTrigger.current ?? minHeightInput.current)?.focus(),
                );
            });
    };

    const selectModel = (id: string | null) => {
        setModelId(id);
        const model = rideModels.find(option => option.id === id);
        if (!model) return;
        setManufacturerId(manufacturerId || model.manufacturer.id);
        // See ADR 0004: the Category of an existing Ride cannot change.
        const stats = copyRideModelStats({ category: ride.category, minHeight, maxHeight, coaster }, model, true);
        setMinHeight(stats.minHeight);
        setMaxHeight(stats.maxHeight);
        setCoaster(stats.coaster);
    };

    const facts = [
        { label: 'Park', value: parkLink },
        { label: 'Category', value: categoryName(ride.category) },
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
            label: 'Ride Model',
            value: ride.ride_model ? (
                <Link href={rideModelUrl(ride.ride_model)} className={cn(textLink, touchTarget)}>
                    {ride.ride_model.name}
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
        // See ADR 0004.
        ...(
            [
                ['Relocated from', ride.relocated_from],
                ['Relocated to', ride.relocated_to],
            ] as const
        ).flatMap(([label, linkedRide]) =>
            linkedRide
                ? [
                      {
                          label,
                          value: (
                              <Link href={rideUrl(linkedRide)} className={cn(textLink, touchTarget)}>
                                  {linkedRide.name}
                              </Link>
                          ),
                      },
                  ]
                : [],
        ),
        // See ADR 0005.
        ...(ride.category === 'coaster' ? coasterFacts(ride.coaster) : []),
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
                                ride_model: modelId ?? '',
                                relocated_from: relocatedFrom,
                                min_height_cm: minHeight.trim(),
                                max_height_cm: maxHeight.trim(),
                                ...(ride.category === 'coaster' ? { coaster: JSON.stringify(coaster) } : {}),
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
                        onValueChange={id => {
                            setManufacturerId(id);
                            if (id !== manufacturerId) setModelId(null);
                        }}
                        triggerRef={manufacturerTrigger}
                    />
                    <FieldError />
                </Field>
                <RideModelField
                    models={rideModels}
                    manufacturerId={manufacturerId}
                    value={modelId}
                    onValueChange={selectModel}
                />
                <RelocatedFromField value={relocatedFrom} onChange={event => setRelocatedFrom(event.target.value)} />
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
                {/* See ADR 0005. */}
                {ride.category === 'coaster' && <CoasterStatsFields value={coaster} onChange={setCoaster} />}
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
