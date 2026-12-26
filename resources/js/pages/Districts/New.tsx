import { cn } from 'cn';
import { useState } from 'react';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { ParkForm, ParkNameField } from '@/components/park-editors';
import { ResortBreadcrumb, resortParam } from '@/components/resort-breadcrumb';
import { Breadcrumbs, Section } from '@/components/sheet';
import { StatusSelect } from '@/components/status-select';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading } from '@/components/text';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { store } from '@/generated/routes/districts';
import type { DistrictNewProps, ParkStatus } from '@/generated/types';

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

export default function DistrictNew({ resort }: DistrictNewProps) {
    const action = store.url({ resort: resortParam(resort) });
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>{[<ResortBreadcrumb key={resort.id} resort={resort} />, 'New District']}</Breadcrumbs>
            <h1 className={cn('my-5', pageHeading)}>New District</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New District" optionalDate="began">
                <ParkNameField initial={draftText(data, 'name')} />
                <FirstStatus
                    status={draftText(data, 'status') as ParkStatus | undefined}
                    began={draftText(data, 'began')}
                />
            </ParkForm>
        </>
    );
}
