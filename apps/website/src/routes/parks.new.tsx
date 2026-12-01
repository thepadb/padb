// Creating a Park: an empty sheet in edit mode, for onboarded Contributors only. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type { Status } from '@padb/api-client';
import { createFileRoute, Link, redirect, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { Breadcrumbs, Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { parkParam } from '@/lib/park';
import { createPark } from '@/lib/park-edit';
import type { ParkErrors } from '@/lib/park-save';
import type { PartialDate } from '@/lib/partial-date';
import { statuses, statusName } from '@/lib/status';

const statusItems = statuses.map(value => ({ value, label: statusName(value) }));

export const Route = createFileRoute('/parks/new')({
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/parks/new' } });
    },
    head: () => ({ meta: [{ title: 'New Park - Parks & Attractions Database' }] }),
    component: NewParkPage,
});

function NewParkPage() {
    const router = useRouter();
    const [errors, setErrors] = useState<ParkErrors>({});
    const [began, setBegan] = useState<PartialDate | null>(null);
    const [busy, setBusy] = useState(false);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" to="/parks" className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    'New Park',
                ]}
            </Breadcrumbs>
            <h1 className={cn(pageHeading, 'mt-4 mb-8')}>New Park</h1>
            <Form
                aria-label="New Park"
                errors={errors}
                noValidate
                className="grid max-w-xl"
                onFormSubmit={async (values: Record<string, unknown>) => {
                    setBusy(true);
                    const result = await createPark({
                        data: {
                            name: String(values.name ?? ''),
                            country: String(values.country ?? ''),
                            status: (values.status as Status | null | undefined) ?? null,
                            began,
                        },
                    });
                    setBusy(false);
                    if ('errors' in result) return setErrors(result.errors);
                    await router.navigate({ to: '/parks/$park', params: { park: parkParam(result.park) } });
                }}
            >
                <Field name="name" className="pb-8">
                    <FieldLabel>Name</FieldLabel>
                    <Input type="text" autoComplete="off" />
                    <FieldDescription>The name it goes by now.</FieldDescription>
                    <FieldError />
                </Field>
                <Section title="Details">
                    <Field name="country">
                        <FieldLabel>Country</FieldLabel>
                        <CountryCombobox name="country" />
                        <FieldError />
                    </Field>
                </Section>
                <Section title="Status History">
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field name="status">
                            <FieldLabel>Status</FieldLabel>
                            <Select items={statusItems} name="status">
                                <SelectTrigger>
                                    <SelectValue placeholder="Choose a Status" />
                                </SelectTrigger>
                                <SelectContent alignItemWithTrigger={false}>
                                    {statusItems.map(item => (
                                        <SelectItem key={item.value} value={item.value}>
                                            {item.label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                            <FieldDescription>What it is doing now, if you know.</FieldDescription>
                            <FieldError />
                        </Field>
                        <Field name="began">
                            <FieldLabel>From</FieldLabel>
                            <PartialDatePicker value={began} onValueChange={setBegan} />
                            <FieldError />
                        </Field>
                    </div>
                </Section>
                <div className="grid gap-3">
                    <SaveButtons failure={errors.failure} busy={busy} />
                </div>
            </Form>
        </>
    );
}
