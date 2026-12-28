import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { useState } from 'react';
import { ParkForm, ParkNameField } from '@/components/park-editors';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { RideModelStatsFields } from '@/components/ride-model-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { index, store } from '@/generated/routes/ride_models';
import type { RideModelNewProps } from '@/generated/types';
import { coasterDraft, groupCoasterFields } from '@/lib/ride';

export default function RideModelNew({ manufacturers }: RideModelNewProps) {
    const { url } = usePage();
    const action = store.url();
    const { data } = useTermsDraft(action);
    const requested = new URLSearchParams(url.split('?')[1]).get('manufacturer');
    const maker = manufacturers.find(record => record.id === requested);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="models" href={index.url()} className={cn(textLink, touchTarget)}>
                        Ride Models
                    </Link>,
                    'New Ride Model',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Ride Model</h1>
            <ParkForm
                key={data ? 'restored' : 'new'}
                action={action}
                label="New Ride Model"
                transform={groupCoasterFields}
            >
                <ParkNameField initial={draftText(data, 'name')} />
                <Section title="Details">
                    <div className="space-y-4">
                        <ManufacturerField
                            manufacturers={manufacturers}
                            initial={data ? draftText(data, 'manufacturer') || null : (maker?.id ?? null)}
                        />
                        <RideModelStatsFields
                            initialCategory={draftText(data, 'category') || null}
                            minHeight={draftText(data, 'min_height_cm') ?? ''}
                            maxHeight={draftText(data, 'max_height_cm') ?? ''}
                            initialCoaster={coasterDraft(undefined, draftText(data, 'coaster'))}
                        />
                    </div>
                </Section>
            </ParkForm>
        </>
    );
}

function ManufacturerField({ manufacturers, initial }: RideModelNewProps & { initial: string | null }) {
    const [manufacturer, setManufacturer] = useState(initial);
    return (
        <Field name="manufacturer">
            <input type="hidden" name="manufacturer" value={manufacturer ?? ''} />
            <FieldLabel>Manufacturer</FieldLabel>
            <OptionalRecordSelect
                records={manufacturers}
                emptyLabel="Choose a Manufacturer"
                value={manufacturer}
                onValueChange={setManufacturer}
            />
            <FieldError />
        </Field>
    );
}
