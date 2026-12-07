import { Form } from '@base-ui/react/form';
import type { Role } from '@padb/api-client/internal';
import { createFileRoute, Link, notFound } from '@tanstack/react-router';
import { cn } from 'cn';
import type * as React from 'react';
import { useRef, useState } from 'react';
import { BanControls } from '@/components/ban-controls';
import { ReviewStandingControls } from '@/components/review-standing-controls';
import { RoleControls } from '@/components/role-controls';
import { CountryCombobox } from '@/components/country-combobox';
import { DeleteAccount } from '@/components/delete-account';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { type Preview, PreviewLink } from '@/components/preview-card';
import { Facts } from '@/components/sheet';
import { TermsDialog } from '@/components/terms-gate';
import { pageHeading, quietNote, sectionHeading, textLink, touchTarget } from '@/components/text';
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
import type { PartialDate } from '@/lib/partial-date';
import { statusItems, statusLine } from '@/lib/status';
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

type Errors = Record<string, string>;

function validate(values: Record<string, unknown>): Errors {
    const errors: Errors = {};
    if (!String(values.name ?? '').trim()) errors.name = "Enter the Park's name.";
    if (!values.status) errors.status = "Choose the Park's Status.";
    if (!values.country) errors.country = 'Choose the country the Park is in.';
    return errors;
}

function ComponentsPage() {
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
                <Example title="Preview Card">
                    <PreviewSamples />
                </Example>
                <Example title="Delete account">
                    {/* Never deletes: confirming shows the refusal an old session gets, link and all */}
                    <DeleteAccount
                        send={async () => ({
                            failure: 'You signed in over a day ago. Sign in again, then delete your account.',
                            signInAgain: true,
                        })}
                    />
                </Example>
                <Example title="Ban">
                    <BanSample />
                </Example>
                <Example title="Role">
                    <RoleSample />
                </Example>
                <Example title="Review standing">
                    <ReviewStandingSample />
                </Example>
                <Example title="Terms dialog">
                    <TermsDialogSample />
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

/** The terms dialog, opened by a button of its own; accepting here records nothing, and just closes it. */
function TermsDialogSample() {
    const hydrated = useHydrated();
    const [open, setOpen] = useState(false);
    // Only once hydrated: pressed before then, it would do nothing
    if (!hydrated) return null;
    return (
        <div>
            <Button variant="outline" onClick={() => setOpen(true)}>
                Show the terms dialog
            </Button>
            <TermsDialog
                open={open}
                accept={async () => undefined}
                onCancel={() => setOpen(false)}
                onAccepted={async () => setOpen(false)}
            />
        </div>
    );
}

/** Ban and Unban, banning no one: each only flips what the sample shows. */
function BanSample() {
    const [banned, setBanned] = useState(false);
    const moderation = {
        ...unchangedRole,
        ...(banned
            ? { banned_at: '2026-12-03T10:15:00Z', banned_by: 'system', can_ban: true }
            : { banned_at: null, banned_by: null, can_ban: true }),
    };
    return (
        <BanControls
            username="sample_vandal"
            moderation={moderation}
            onChanged={async () => setBanned(now => !now)}
            ban={async () => ({ done: true })}
            unban={async () => ({ done: true })}
        />
    );
}

/** A sample account's moderation with its role never changed, for an Admin, who may change it; past review. */
const unchangedRole = { role_changed_at: null, role_changed_by: null, can_change_role: true, in_review: false };

/** The role select, changing no one's role: each change only shows the chosen role, changed by the system Contributor. */
function RoleSample() {
    const [role, setRole] = useState<Role>('moderator');
    const [changed, setChanged] = useState(false);
    const moderation = {
        banned_at: null,
        banned_by: null,
        can_ban: true,
        ...unchangedRole,
        ...(changed && { role_changed_at: '2026-12-03T10:15:00Z', role_changed_by: 'system' }),
    };
    // Kept until the profile would reload, as the real one does
    const chosen = useRef<Role>(role);
    return (
        <RoleControls
            username="sample_editor"
            role={role}
            moderation={moderation}
            onChanged={async () => {
                setRole(chosen.current);
                setChanged(true);
            }}
            send={async (_, next) => {
                chosen.current = next;
                return { done: true };
            }}
        />
    );
}

/** Promote and Demote, changing no one's review: each only flips what the sample shows. */
function ReviewStandingSample() {
    const [inReview, setInReview] = useState(true);
    return (
        <ReviewStandingControls
            username="sample_newcomer"
            inReview={inReview}
            changes
            onChanged={async () => setInReview(now => !now)}
            promote={async () => ({ done: true })}
            demote={async () => ({ done: true })}
        />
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

// Made up: nothing on the site links to another record yet, so the Parks list stands in for each record's page
const previews = {
    resort: {
        kind: 'resort',
        name: 'Hollowmere Resort',
        line: statusLine([{ status: 'operating', began: '1987-05' }]),
        children: [
            'Hollowmere Adventure Park',
            'Hollowmere Water World',
            'The Lakeside Hotel',
            'Hollowmere Lodge',
            'Splash Landing Hotel',
        ],
    },
    park: {
        kind: 'park',
        name: 'Hollowmere Adventure Park',
        line: statusLine([
            { status: 'operating', began: '1987-05' },
            { status: 'closed', began: '2001' },
            { status: 'operating', began: '2004-03-27' },
        ]),
        children: ['The Lantern', 'Gullwing'],
    },
    empty: {
        kind: 'park',
        name: 'Brackenfield Gardens',
        line: statusLine([{ status: 'under_construction', began: '2025' }]),
        children: [],
    },
    ride: {
        kind: 'ride',
        name: 'The Lantern',
        line: statusLine([
            { status: 'operating', began: '1994' },
            { status: 'refurbishing', began: '2025-04' },
        ]),
        park: 'Hollowmere Adventure Park',
        manufacturer: 'Vekoma',
        category: 'Coaster',
    },
} satisfies Record<string, Preview>;

/** A link to each kind of record, standing on its own as in a sheet's facts. Never on grids. */
function PreviewSamples() {
    const link = (preview: Preview) => (
        <PreviewLink preview={preview} render={<Link to="/parks" />} className={cn(textLink, touchTarget)}>
            {preview.name}
        </PreviewLink>
    );
    return (
        <Facts
            facts={[
                { label: 'Resort', value: link(previews.resort) },
                { label: 'Park', value: link(previews.park) },
                { label: 'Park with no Rides', value: link(previews.empty) },
                { label: 'Ride', value: link(previews.ride) },
            ]}
        />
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
