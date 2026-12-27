import { Form } from '@base-ui/react/form';
import { Link, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import type * as React from 'react';
import { useState } from 'react';
import { ApiKeyBlocks } from '@/components/api-key-blocks';
import { BanControls } from '@/components/ban-controls';
import { CountryCombobox } from '@/components/country-combobox';
import { DeleteAccount } from '@/components/delete-account';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { type Preview, PreviewLink } from '@/components/preview-card';
import { ReviewStandingControls } from '@/components/review-standing-controls';
import { RoleControls } from '@/components/role-controls';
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
import { index as parksIndex } from '@/generated/routes/parks';
import type { ComponentsProps, ModerationResource, Role, SharedProps } from '@/generated/types';
import type { ModerationSend } from '@/lib/moderation';
import { statusLine } from '@/lib/status';
import { useHydrated } from '@/lib/use-hydrated';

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
                <Example title="Terms dialog">
                    <TermsDialogSample />
                </Example>
                <Example title="Ban">
                    <BanSample />
                </Example>
                <Example title="API key blocks">
                    <ApiKeyBlockSample />
                </Example>
                <Example title="Role">
                    <RoleSample />
                </Example>
                <Example title="Review standing">
                    <ReviewStandingSample />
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
                <DeleteAccount
                    returnTo="/dev/components"
                    refuseWith="You signed in over a day ago. Sign in again, then delete your account."
                />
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

function TermsDialogSample() {
    const { termsVersion } = usePage<SharedProps>().props;
    const [open, setOpen] = useState(false);
    const close = () => setOpen(false);
    return (
        <>
            <Button variant="outline" onClick={() => setOpen(true)}>
                Ask for the new terms
            </Button>
            <TermsDialog open={open} termsVersion={termsVersion} onCancel={close}>
                <div className="flex flex-wrap gap-2 border-t p-4">
                    <Button onClick={close}>Accept and continue</Button>
                    <Button variant="outline" onClick={close}>
                        Cancel
                    </Button>
                </div>
            </TermsDialog>
        </>
    );
}

// Samples change only their own state; they must never send anything. See ADR 0013
const sampleDay = '2026-12-03T10:15:00Z';
const sampleModeration: ModerationResource = {
    banned_at: null,
    banned_by: null,
    can_ban: true,
    role_changed_at: null,
    role_changed_by: null,
    role_options: ['contributor', 'trusted_contributor', 'moderator', 'admin'],
    in_review: true,
    can_change_standing: true,
    api_keys: [],
};

function BanSample() {
    const [moderation, setModeration] = useState(sampleModeration);
    const send: ModerationSend = async (_, action) => {
        const banning = action === 'ban';
        setModeration(current => ({
            ...current,
            banned_at: banning ? sampleDay : null,
            banned_by: banning ? 'system' : null,
        }));
        return null;
    };
    return <BanControls username="sample_vandal" moderation={moderation} send={send} />;
}

function ApiKeyBlockSample() {
    const [blocked, setBlocked] = useState(false);
    return (
        <ApiKeyBlocks
            label="sample_vandal’s API keys"
            items={[
                {
                    username: 'sample_vandal',
                    canBlock: true,
                    key: {
                        id: 'sample',
                        name: 'Sample app',
                        prefix: 'padb_Sample1',
                        created_at: sampleDay,
                        last_used_at: null,
                        blocked,
                        revoked: false,
                    },
                },
            ]}
            send={async (_, __, next) => {
                setBlocked(next);
                return null;
            }}
        />
    );
}

function RoleSample() {
    const [role, setRole] = useState<Role>('moderator');
    const [moderation, setModeration] = useState(sampleModeration);
    const send: ModerationSend = async (_, __, data) => {
        setRole(data?.role as Role);
        setModeration(current => ({ ...current, role_changed_at: sampleDay, role_changed_by: 'system' }));
        return null;
    };
    return <RoleControls username="sample_editor" role={role} moderation={moderation} send={send} />;
}

function ReviewStandingSample() {
    const [inReview, setInReview] = useState(true);
    const send: ModerationSend = async (_, action) => {
        setInReview(action === 'demote');
        return null;
    };
    return <ReviewStandingControls username="sample_newcomer" inReview={inReview} changes send={send} />;
}

function Example({ title, children }: { title: string; children: React.ReactNode }) {
    return (
        <section className="grid gap-3">
            <h2 className={sectionHeading}>{title}</h2>
            {children}
        </section>
    );
}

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

function PreviewSamples() {
    const link = (preview: Preview) => (
        <PreviewLink preview={preview} render={<Link href={parksIndex.url()} />} className={cn(textLink, touchTarget)}>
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

function SampleForm() {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [result, setResult] = useState<string>('');
    const [opened, setOpened] = useState<string | null>(null);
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
                        ? `Looks good: ${values.name}, ${values.status}, in ${values.country}.${values.opened ? ` Opened: ${values.opened}.` : ''} Nothing was saved.`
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
