import { Form } from '@base-ui/react/form';
import { createFileRoute, notFound } from '@tanstack/react-router';
import { cn } from 'cn';
import type * as React from 'react';
import { useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { pageHeading, quietNote, sectionHeading } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { PartialDate } from '@/lib/partial-date';
import { statuses, statusName } from '@/lib/status';
import { useHydrated } from '@/lib/use-hydrated';

// Development only: a production build answers 404 here and leaves the page's code out (#50)
export const Route = createFileRoute('/dev/components')({
    beforeLoad: () => {
        if (!import.meta.env.DEV) {
            throw notFound();
        }
    },
    head: () => ({ meta: [{ title: 'Components - Parks & Attractions Database' }] }),
    component: import.meta.env.DEV ? ComponentsPage : () => null,
});

const statusItems = statuses.map(value => ({ value, label: statusName(value) }));

type Errors = Record<string, string>;

function validate(values: Record<string, unknown>): Errors {
    const errors: Errors = {};
    if (!String(values.name ?? '').trim()) errors.name = 'Enter the Park’s name.';
    if (!values.status) errors.status = 'Choose the Park’s Status.';
    if (!values.country) errors.country = 'Choose the country the Park is in.';
    return errors;
}

function ComponentsPage() {
    return (
        <>
            <h1 className={pageHeading}>Components</h1>
            <p className={cn(quietNote, 'mt-2')}>
                The form components, for building pages with. Only in development. See the design guide.
            </p>
            <div className="mt-8 grid max-w-xl gap-10">
                <Example title="Button">
                    <div className="flex flex-wrap gap-2">
                        <Button>Save</Button>
                        <Button variant="outline">Cancel</Button>
                        <Button variant="ghost">Edit</Button>
                        <Button disabled>Saving</Button>
                    </div>
                </Example>
                <SampleForm />
            </div>
        </>
    );
}

function Example({ title, children }: { title: string; children: React.ReactNode }) {
    return (
        <section className="grid gap-3">
            <h2 className={sectionHeading}>{title}</h2>
            {children}
        </section>
    );
}

/** Each field in a form that checks itself, so errors can be seen. Nothing is saved. */
function SampleForm() {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [result, setResult] = useState<string>('');
    const [opened, setOpened] = useState<PartialDate | null>(null);
    return (
        <Form
            aria-label="Sample Park"
            errors={errors}
            noValidate
            onFormSubmit={values => {
                const found = validate(values);
                setErrors(found);
                setResult(
                    Object.keys(found).length === 0
                        ? `Looks good: ${values.name}, ${values.status}, in ${values.country}${values.opened ? `, opened ${values.opened}` : ''}. Nothing was saved.`
                        : '',
                );
            }}
            className="grid gap-10"
        >
            <Example title="Field and text input">
                <Field name="name">
                    <FieldLabel>Name</FieldLabel>
                    <Input placeholder="e.g. Hollowmere Adventure Park" />
                    <FieldError />
                </Field>
                <Field name="original_name">
                    <FieldLabel>Original Name</FieldLabel>
                    <Input placeholder="In the language the Park uses" />
                    <FieldDescription>Leave blank if it’s the same as the name.</FieldDescription>
                </Field>
            </Example>
            <Example title="Select">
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
                    <FieldDescription>What the Park is doing now.</FieldDescription>
                    <FieldError />
                </Field>
            </Example>
            <Example title="Country combobox">
                <Field name="country">
                    <FieldLabel>Country</FieldLabel>
                    <CountryCombobox name="country" />
                    <FieldError />
                </Field>
            </Example>
            <Example title="Partial Date picker">
                <Field name="opened">
                    <FieldLabel>Opened</FieldLabel>
                    <PartialDatePicker name="opened" value={opened} onValueChange={setOpened} />
                    <FieldDescription>Save at the year, month or day you know.</FieldDescription>
                </Field>
                {/* The value as the API takes it, a Partial Date at its own precision (ADR 0010) */}
                <p className={quietNote}>
                    Partial Date: <code>{opened ?? 'none'}</code>
                </p>
            </Example>
            <div className="flex flex-wrap items-center gap-3 border-t pt-4">
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && <Button type="submit">Check</Button>}
                <p role="status" className="text-sm font-medium">
                    {result}
                </p>
            </div>
        </Form>
    );
}
