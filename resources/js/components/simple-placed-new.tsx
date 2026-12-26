import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useState } from 'react';
import { ParkForm, ParkNameField } from '@/components/park-editors';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { StatusSelect } from '@/components/status-select';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { index as parksIndex } from '@/generated/routes/parks';
import type { OwnerResource, ParkStatus, ShowNewProps } from '@/generated/types';
import { ownerUrl, ownerValue } from '@/lib/owner';
import type { PartialDate } from '@/lib/partial-date';

type NewProps = Omit<ShowNewProps, 'park'> & {
    park: ShowNewProps['park'] | null;
    owner?: OwnerResource;
    action: string;
    label: string;
};

export function SimplePlacedNew({ action, label, ...props }: NewProps) {
    const { data } = useTermsDraft(action);
    return <SimplePlacedNewForm key={data ? 'restored' : 'new'} {...props} action={action} label={label} data={data} />;
}

function SimplePlacedNewForm({
    park,
    owner,
    areas,
    data,
    action,
    label,
}: NewProps & { data: ReturnType<typeof useTermsDraft>['data'] }) {
    const title = `New ${label}`;
    const location = owner ?? (park && { ...park, type: 'park' as const });
    const [areaId, setAreaId] = useState<string | null>(draftText(data, 'area') ?? null);
    const [status, setStatus] = useState<ParkStatus | null>(
        (draftText(data, 'status') as ParkStatus | undefined) ?? null,
    );
    const [began, setBegan] = useState<PartialDate | null>(draftText(data, 'began') ?? null);

    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    ...(location
                        ? [
                              <Link key="owner" href={ownerUrl(location)} className={cn(textLink, touchTarget)}>
                                  {location.name}
                              </Link>,
                          ]
                        : []),
                    title,
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>{title}</h1>
            <ParkForm action={action} label={title}>
                {owner ? (
                    <Field name="owner">
                        <input type="hidden" name="owner" value={ownerValue(owner)} />
                        <FieldError />
                    </Field>
                ) : (
                    <input type="hidden" name="park" value={park?.id ?? ''} />
                )}
                <input type="hidden" name="area" value={areaId ?? ''} />
                <input type="hidden" name="status" value={status ?? ''} />
                <input type="hidden" name="began" value={began ?? ''} />
                <ParkNameField initial={draftText(data, 'name')} />
                {areas.length > 0 && (
                    <Section title="Details">
                        <div className="space-y-4">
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
                        </div>
                    </Section>
                )}
                <Section title="Status">
                    <div className="space-y-4">
                        <Field name="status">
                            <FieldLabel>Current Status</FieldLabel>
                            <StatusSelect value={status} onValueChange={setStatus} />
                            <FieldError />
                        </Field>
                        <Field name="began">
                            <FieldLabel>From</FieldLabel>
                            <PartialDatePicker value={began} onValueChange={setBegan} />
                            <FieldError />
                        </Field>
                    </div>
                </Section>
            </ParkForm>
        </>
    );
}
