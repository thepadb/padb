// Creating a Park: an empty sheet in edit mode, for onboarded Contributors only. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type { Status } from '@padb/api-client';
import { createFileRoute, Link, redirect, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { StatusSelect } from '@/components/status-select';
import { useTermsGate } from '@/components/terms-gate';
import { Breadcrumbs, Section } from '@/components/sheet';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { parkParam } from '@/lib/park';
import { createPark } from '@/lib/park-edit';
import { yourRevisionsId } from '@/lib/revisions';
import { type ParkErrors, termsOutdated } from '@/lib/park-save';
import type { PartialDate } from '@/lib/partial-date';
import { needsTerms } from '@/lib/viewer';

export const Route = createFileRoute('/parks/new')({
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/parks/new' } });
        if (needsTerms(viewer)) throw redirect({ to: '/accept-terms', search: { redirect: '/parks/new' } });
    },
    head: () => ({ meta: [{ title: 'New Park - Parks & Attractions Database' }] }),
    component: NewParkPage,
});

function NewParkPage() {
    const router = useRouter();
    const [errors, setErrors] = useState<ParkErrors>({});
    const [began, setBegan] = useState<PartialDate | null>(null);
    const [busy, setBusy] = useState(false);
    const terms = useTermsGate();
    /** Saves the Park as `choice`; if the terms changed since the page loaded, accepting them sends it again. */
    const create = async (choice: Parameters<typeof createPark>[0]['data']): Promise<unknown> => {
        setBusy(true);
        const result = await createPark({ data: choice });
        setBusy(false);
        if ('errors' in result && termsOutdated(result.errors)) return terms.ask(() => create(choice));
        if ('errors' in result) return setErrors(result.errors);
        // It has no page until it's accepted, so its author follows it in Your Revisions. See ADR 0013
        if ('pending' in result)
            return router.navigate({ to: '/settings', search: { created: 'pending' }, hash: yourRevisionsId });
        await router.navigate({ to: '/parks/$park', params: { park: parkParam(result.live) } });
    };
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
                onFormSubmit={(values: Record<string, unknown>) =>
                    create({
                        name: String(values.name ?? ''),
                        country: String(values.country ?? ''),
                        status: (values.status as Status | null | undefined) ?? null,
                        began,
                    })
                }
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
                            <StatusSelect name="status" />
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
