import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useState } from 'react';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { ParkCountryField, ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { StatusSelect } from '@/components/status-select';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { index as parksIndex } from '@/generated/routes/parks';
import { store } from '@/generated/routes/resorts';
import type { ParkStatus } from '@/generated/types';

function FirstStatus({ status, began }: { status?: ParkStatus; began?: string }) {
    const [value, setValue] = useState<ParkStatus | null>(status ?? null);
    return (
        <Section title="Status History">
            <div className="grid gap-4 sm:grid-cols-2">
                <Field name="status">
                    <FieldLabel>Status</FieldLabel>
                    <StatusSelect name="status" value={value} onValueChange={setValue} />
                    <FieldDescription>What it is doing now, if you know.</FieldDescription>
                    <FieldError />
                </Field>
                <Field name="began">
                    <FieldLabel>From</FieldLabel>
                    <PartialDatePicker name="began" defaultValue={began} />
                    <FieldError />
                </Field>
            </div>
        </Section>
    );
}

export default function ResortNew() {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    'New Resort',
                ]}
            </Breadcrumbs>
            <h1 className={cn('my-5', pageHeading)}>New Resort</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New Resort" optionalDate="began">
                <ParkNameField initial={draftText(data, 'name')} />
                <Section title="Details">
                    <ParkCountryField initial={draftText(data, 'country')} />
                </Section>
                <FirstStatus
                    status={draftText(data, 'status') as ParkStatus | undefined}
                    began={draftText(data, 'began')}
                />
            </ParkForm>
        </>
    );
}
