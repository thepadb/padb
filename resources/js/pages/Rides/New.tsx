import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useState } from 'react';
import { CoasterStatsFields } from '@/components/coaster-stats';
import { ParkForm, ParkNameField } from '@/components/park-editors';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { CategorySelect, OptionalRecordSelect, RelocatedFromField, RideModelField } from '@/components/ride-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { StatusSelect } from '@/components/status-select';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { index as parksIndex } from '@/generated/routes/parks';
import { store } from '@/generated/routes/rides';
import type { Category, ParkStatus, RideNewProps } from '@/generated/types';
import { parkUrl } from '@/lib/park';
import type { PartialDate } from '@/lib/partial-date';
import { coasterDraft, copyRideModelStats, groupCoasterFields } from '@/lib/ride';

export default function RideNew(props: RideNewProps) {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return <RideNewForm key={data ? 'restored' : 'new'} {...props} data={data} />;
}

function RideNewForm({
    park,
    areas,
    manufacturers,
    ride_models: rideModels,
    data,
}: RideNewProps & { data: ReturnType<typeof useTermsDraft>['data'] }) {
    const action = store.url();
    const [category, setCategory] = useState<Category | null>(
        (draftText(data, 'category') as Category | undefined) ?? null,
    );
    const [areaId, setAreaId] = useState<string | null>(draftText(data, 'area') ?? null);
    const [manufacturerId, setManufacturerId] = useState<string | null>(draftText(data, 'manufacturer') ?? null);
    const [modelId, setModelId] = useState<string | null>(draftText(data, 'ride_model') || null);
    const [status, setStatus] = useState<ParkStatus | null>(
        (draftText(data, 'status') as ParkStatus | undefined) ?? null,
    );
    const [began, setBegan] = useState<PartialDate | null>(draftText(data, 'began') ?? null);
    const [minHeight, setMinHeight] = useState(draftText(data, 'min_height_cm') ?? '');
    const [maxHeight, setMaxHeight] = useState(draftText(data, 'max_height_cm') ?? '');
    const [coaster, setCoaster] = useState(() => coasterDraft(undefined, draftText(data, 'coaster')));
    const selectModel = (id: string | null) => {
        setModelId(id);
        const model = rideModels.find(option => option.id === id);
        if (!model) return;
        setManufacturerId(manufacturerId || model.manufacturer.id);
        const stats = copyRideModelStats({ category, minHeight, maxHeight, coaster }, model);
        setCategory(stats.category);
        setMinHeight(stats.minHeight);
        setMaxHeight(stats.maxHeight);
        setCoaster(stats.coaster);
    };
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    <Link key="park" href={parkUrl(park)} className={cn(textLink, touchTarget)}>
                        {park.name}
                    </Link>,
                    'New Ride',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Ride</h1>
            <ParkForm action={action} label="New Ride" transform={groupCoasterFields}>
                <input type="hidden" name="park" value={park.id} />
                <input type="hidden" name="category" value={category ?? ''} />
                <input type="hidden" name="area" value={areaId ?? ''} />
                <input type="hidden" name="manufacturer" value={manufacturerId ?? ''} />
                <input type="hidden" name="ride_model" value={modelId ?? ''} />
                <input type="hidden" name="status" value={status ?? ''} />
                <input type="hidden" name="began" value={began ?? ''} />
                <ParkNameField initial={draftText(data, 'name')} />
                <Section title="Details">
                    <div className="space-y-4">
                        <Field name="category">
                            <FieldLabel>Category</FieldLabel>
                            <CategorySelect value={category} onValueChange={setCategory} />
                            <FieldError />
                        </Field>
                        {areas.length > 0 && (
                            <Field name="area">
                                <FieldLabel>Area</FieldLabel>
                                <OptionalRecordSelect
                                    records={areas}
                                    emptyLabel="No Area"
                                    value={areaId}
                                    onValueChange={setAreaId}
                                />
                                <FieldError />
                            </Field>
                        )}
                        <Field name="manufacturer">
                            <FieldLabel>Manufacturer</FieldLabel>
                            <OptionalRecordSelect
                                records={manufacturers}
                                emptyLabel="No Manufacturer"
                                value={manufacturerId}
                                onValueChange={id => {
                                    setManufacturerId(id);
                                    if (id !== manufacturerId) setModelId(null);
                                }}
                            />
                            <FieldError />
                        </Field>
                        <RideModelField
                            models={rideModels}
                            manufacturerId={manufacturerId}
                            value={modelId}
                            onValueChange={selectModel}
                        />
                        <RelocatedFromField defaultValue={draftText(data, 'relocated_from')} />
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field name="min_height_cm">
                                <FieldLabel>Minimum height (cm)</FieldLabel>
                                <Input
                                    name="min_height_cm"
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
                                    name="max_height_cm"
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
                        {category === 'coaster' && <CoasterStatsFields value={coaster} onChange={setCoaster} />}
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field name="status">
                                <FieldLabel>Status</FieldLabel>
                                <StatusSelect value={status} onValueChange={setStatus} />
                                <FieldError />
                            </Field>
                            <Field name="began">
                                <FieldLabel>From</FieldLabel>
                                <PartialDatePicker value={began} onValueChange={setBegan} />
                                <FieldError />
                            </Field>
                        </div>
                    </div>
                </Section>
            </ParkForm>
        </>
    );
}
