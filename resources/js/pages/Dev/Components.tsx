import { Form } from '@base-ui/react/form';
import { cn } from 'cn';
import type * as React from 'react';
import { useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { pageHeading, quietNote, sectionHeading } from '@/components/text';
import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useHydrated } from '@/lib/use-hydrated';
import type { ComponentsProps } from '@/generated/types';

const statusItems = [
    { value: 'announced', label: 'Announced' },
    { value: 'under_construction', label: 'Under construction' },
    { value: 'operating', label: 'Operating' },
    { value: 'refurbishing', label: 'Refurbishing' },
    { value: 'sbno', label: 'SBNO' },
    { value: 'closed', label: 'Closed' },
    { value: 'demolished', label: 'Demolished' },
    { value: 'relocated', label: 'Relocated' },
];
type Errors = Record<string, string>;

function validate(values: Record<string, unknown>): Errors {
    const errors: Errors = {};
    if (!String(values.name ?? '').trim()) errors.name = "Enter the Park's name.";
    if (!values.status) errors.status = "Choose the Park's Status.";
    if (!values.country) errors.country = 'Choose the country the Park is in.';
    return errors;
}

export default function ComponentsPage(_: ComponentsProps) {
    return (
        <>
            <h1 className={pageHeading}>Components</h1>
            <p className={cn(quietNote, 'mt-2')}>
                The components, for building pages with. Only in development. See the design guide.
            </p>
            <div className="mt-8 grid max-w-xl gap-10">
                <Example title="Button">
                    <div className="flex flex-wrap gap-2">
                        <Button>Save</Button>
                        <Button variant="outline">Cancel</Button>
                        <Button variant="ghost">Edit</Button>
                        <Button variant="destructive">Delete</Button>
                        <Button disabled>Saving</Button>
                    </div>
                </Example>
                <Example title="Avatar and Dropdown Menu">
                    <div className="flex items-center gap-3">
                        <Avatar>
                            <AvatarFallback aria-hidden="true">H</AvatarFallback>
                        </Avatar>
                        <DropdownMenu>
                            <DropdownMenuTrigger render={<Button variant="outline" />}>Open menu</DropdownMenuTrigger>
                            <DropdownMenuContent className="w-56">
                                <DropdownMenuGroup>
                                    <DropdownMenuLabel>hollowmere_fan</DropdownMenuLabel>
                                </DropdownMenuGroup>
                                <DropdownMenuSeparator />
                                <DropdownMenuItem>Settings</DropdownMenuItem>
                                <DropdownMenuItem>Sign out</DropdownMenuItem>
                            </DropdownMenuContent>
                        </DropdownMenu>
                    </div>
                </Example>
                <Example title="Tabs">
                    <Tabs defaultValue="pending">
                        <TabsList aria-label="Revisions">
                            <TabsTrigger value="pending">Pending</TabsTrigger>
                            <TabsTrigger value="recent">Recent</TabsTrigger>
                        </TabsList>
                        <TabsContent value="pending">
                            <p className={quietNote}>Revisions awaiting review.</p>
                        </TabsContent>
                        <TabsContent value="recent">
                            <p className={quietNote}>Revisions Accepted lately.</p>
                        </TabsContent>
                    </Tabs>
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

function SampleForm() {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [result, setResult] = useState<string>('');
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
                        ? `Looks good: ${values.name}, ${values.status}, in ${values.country}. Nothing was saved.`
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
                    <FieldDescription>Leave blank if it's the same as the name.</FieldDescription>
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
            <Example title="Checkbox">
                <Field name="seasonal">
                    <FieldLabel id="seasonal-label" className="flex items-center gap-3 font-normal">
                        {/* Named from the server's HTML too: Base UI links it to its label only once hydrated */}
                        <Checkbox aria-labelledby="seasonal-label" />
                        Seasonal
                    </FieldLabel>
                    <FieldDescription>Runs during only part of the year.</FieldDescription>
                </Field>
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
