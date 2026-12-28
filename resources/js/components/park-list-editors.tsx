// Editing a Park's Areas and histories, and an Event's Occurrences, in place on their sheets: entries are added, changed,
// reordered and removed in the section itself, then saved together. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ArrowDownIcon, ArrowUpIcon, PlusIcon, XIcon } from 'lucide-react';
import type * as React from 'react';
import { useEffect, useId, useRef, useState } from 'react';
import { type MemberDraft, MemberPicker } from '@/components/member-picker';
import { Pencil } from '@/components/park-editors';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { OptionalRecordSelect } from '@/components/ride-editors';
import { StatusSelect } from '@/components/status-select';
import {
    dataTable,
    EmptyNote,
    HistoryTable,
    PartialDate as PartialDateText,
    Section,
    StatusName,
} from '@/components/sheet';
import {
    draftText,
    useResumeTermsDraft,
    useTermsDraft,
    useTermsGate,
    useTermsSubmission,
} from '@/components/terms-gate';
import { compactText, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import {
    change_areas,
    change_name_history,
    change_operator_history,
    change_status_history,
} from '@/generated/routes/parks';
import { change_occurrences } from '@/generated/routes/events';
import type {
    AreaResource,
    EventResource,
    NameHistoryEntryResource,
    OccurrenceMemberResource,
    OperatorRefResource,
    ParkResource,
    ParkStatus,
} from '@/generated/types';
import { operatorUrl } from '@/lib/operator';
import { type PartialDate, partialDateName } from '@/lib/partial-date';
import { recordReviews } from '@/lib/review';
import { statusName } from '@/lib/status';
import { useHydrated } from '@/lib/use-hydrated';

type List = 'areas' | 'name_history' | 'occurrences' | 'operator_history' | 'status_history';
type ParkErrors = Record<string, string>;
type OccurrenceDraft = { id?: string; start: PartialDate | null; end: PartialDate | null; members: Array<MemberDraft> };
type OperatorDraft = { operator: string | null; took_over: PartialDate | null };
type StatusDraft = { status: ParkStatus | null; began: PartialDate | null };

/** An entry being edited: `was` is what it was saved as, or null if added since; `key` follows it as it moves. */
type Row<T> = { key: number; was: T | null; value: T };

/** Where focus goes once the rows have changed: a row's field or button, or the Add button. */
type FocusTarget = { key: number; on: 'field' | 'up' | 'down' | 'remove' } | 'add';

/** A pencil in a section's heading, kept from shifting the heading's height. */
const headingPencil = '-my-3 lg:-my-2';

const iconButton = 'w-11 px-0 lg:w-8';

type EntriesEditorProps<T> = {
    /** Names the form, e.g. "Edit the Areas" */
    label: string;
    list: List;
    /** The fact the API names refusals of the whole list by */
    fact: keyof ParkErrors;
    /** An entry, by position, as a sentence's middle, e.g. "Area 2" or "entry 2" */
    entryName: (position: number) => string;
    /** The Add button's words, e.g. "Add an Area" */
    addLabel: string;
    entries: ReadonlyArray<T>;
    draft?: ReadonlyArray<T>;
    blank: () => T;
    /** An entry as the struck-through text beside it once changed */
    summarise: (entry: T) => string;
    reorderable: boolean;
    /** Why the last entry can't be removed, when it can't, e.g. a Park needing a name */
    keepOne?: string;
    /** The entry's fields; `name` gives each the path the API's refusals name it by */
    fields: (entry: T, set: (entry: T) => void, name: (field: string) => string) => React.ReactNode;
    errors: ParkErrors;
    setErrors: (errors: ParkErrors) => void;
    busy: boolean;
    onSave: (entries: Array<T>) => void;
    onCancel: () => void;
};

/**
 * A list's entries in place of the section's content, each with its fields, its saved value struck through beside
 * them once changed, and buttons to move it and remove it; then Add, and Save and Cancel. Moving, adding and removing
 * keep focus on the entry or the nearest control, and say what happened through a polite status.
 */
function EntriesEditor<T>({
    label,
    list,
    fact,
    entryName,
    addLabel,
    entries,
    draft,
    blank,
    summarise,
    reorderable,
    keepOne,
    fields,
    errors,
    setErrors,
    busy,
    onSave,
    onCancel,
}: EntriesEditorProps<T>) {
    const [rows, setRows] = useState<Array<Row<T>>>(() =>
        (draft ?? entries).map((entry, key) => ({ key, was: draft ? null : entry, value: entry })),
    );
    const nextKey = useRef(rows.length);
    const [said, say] = useState('');
    const form = useRef<HTMLFormElement>(null);
    // The first entry's field when it opens, or Add when there are none
    const [focus, setFocus] = useState<FocusTarget | null>(rows[0] ? { key: rows[0].key, on: 'field' } : 'add');
    useEffect(() => {
        if (!focus || !form.current) return;
        const selector =
            focus === 'add'
                ? '[data-add]'
                : focus.on === 'field'
                  ? `[data-row="${focus.key}"] :is(input, button):not([aria-hidden="true"], [tabindex="-1"])`
                  : `[data-row="${focus.key}"] [data-${focus.on}]`;
        form.current.querySelector<HTMLElement>(selector)?.focus();
        setFocus(null);
    }, [focus]);

    // Errors name entries by position, so any change of positions leaves them pointing at the wrong ones
    const reshape = (next: Array<Row<T>>, target: FocusTarget, words: string) => {
        setRows(next);
        setErrors({});
        setFocus(target);
        say(words);
    };
    const add = () => {
        const key = nextKey.current++;
        reshape(
            [...rows, { key, was: null, value: blank() }],
            { key, on: 'field' },
            `Added ${entryName(rows.length + 1)}.`,
        );
    };
    // Its × stays focusable, saying why through `keepOneNote`, so focus is never dropped
    const lastKept = keepOne !== undefined && rows.length === 1;
    const keepOneNote = useId();
    const remove = (index: number) => {
        if (lastKept) return;
        const next = rows.filter((_, position) => position !== index);
        const neighbour = next[index] ?? next[index - 1];
        reshape(next, neighbour ? { key: neighbour.key, on: 'remove' } : 'add', `Removed ${entryName(index + 1)}.`);
    };
    const move = (index: number, by: -1 | 1) => {
        const next = [...rows];
        const [row] = next.splice(index, 1);
        next.splice(index + by, 0, row);
        const to = index + by;
        // At either end the button pressed can go no further, so focus its opposite
        const atEnd = by === -1 ? to === 0 : to === next.length - 1;
        const on = (by === -1) === atEnd ? 'down' : 'up';
        reshape(next, { key: row.key, on }, `Moved to ${to + 1} of ${next.length}.`);
    };
    const set = (index: number) => (value: T) =>
        setRows(current => current.map((row, position) => (position === index ? { ...row, value } : row)));

    // A refusal of the whole list, not one entry, goes above Save
    const entryRefused = Object.keys(errors).some(path => path.startsWith(`${list}[`));
    const failure = errors.save ?? (entryRefused ? undefined : errors[fact]);
    const Items = reorderable ? 'ol' : 'ul';
    return (
        <Form
            ref={form}
            aria-label={label}
            errors={errors}
            noValidate
            className="grid gap-4"
            onFormSubmit={() => onSave(rows.map(row => row.value))}
        >
            {rows.length > 0 && (
                <Items className="grid gap-3">
                    {rows.map((row, index) => {
                        const name = entryName(index + 1);
                        const was = row.was === null ? null : summarise(row.was);
                        return (
                            <li key={row.key} data-row={row.key}>
                                <fieldset className="grid gap-3 rounded-md border p-3">
                                    <legend className="sr-only">{capitalised(name)}</legend>
                                    {was !== null && was !== summarise(row.value) && (
                                        <del className={cn(compactText, 'text-muted-foreground')}>
                                            <span className="sr-only">Currently </span>
                                            {was}
                                        </del>
                                    )}
                                    <div className="flex flex-wrap items-start gap-3">
                                        {fields(row.value, set(index), field => `${list}[${index}].${field}`)}
                                        <div className="flex gap-1 self-end">
                                            {reorderable && (
                                                <>
                                                    <Button
                                                        variant="ghost"
                                                        className={iconButton}
                                                        aria-label={`Move ${name} up`}
                                                        data-up
                                                        disabled={index === 0}
                                                        focusableWhenDisabled
                                                        onClick={() => move(index, -1)}
                                                    >
                                                        <ArrowUpIcon aria-hidden="true" />
                                                    </Button>
                                                    <Button
                                                        variant="ghost"
                                                        className={iconButton}
                                                        aria-label={`Move ${name} down`}
                                                        data-down
                                                        disabled={index === rows.length - 1}
                                                        focusableWhenDisabled
                                                        onClick={() => move(index, 1)}
                                                    >
                                                        <ArrowDownIcon aria-hidden="true" />
                                                    </Button>
                                                </>
                                            )}
                                            <Button
                                                variant="ghost"
                                                className={iconButton}
                                                aria-label={`Remove ${name}`}
                                                data-remove
                                                disabled={lastKept}
                                                focusableWhenDisabled
                                                aria-describedby={lastKept ? keepOneNote : undefined}
                                                onClick={() => remove(index)}
                                            >
                                                <XIcon aria-hidden="true" />
                                            </Button>
                                        </div>
                                    </div>
                                </fieldset>
                            </li>
                        );
                    })}
                </Items>
            )}
            {lastKept && (
                <p id={keepOneNote} className={quietNote}>
                    {keepOne}
                </p>
            )}
            <p role="status" className="sr-only">
                {said}
            </p>
            <div>
                <Button variant="outline" data-add onClick={add}>
                    <PlusIcon aria-hidden="true" />
                    {addLabel}
                </Button>
            </div>
            <SaveButtons failure={failure} busy={busy} onCancel={onCancel} />
        </Form>
    );
}

/** `words` with its first letter a capital, e.g. for a legend. */
const capitalised = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** A field of an entry, taking an even share of the row. */
const entryField = 'min-w-0 flex-1 basis-44';

type SectionEdit = { parkParam: string; version: string; editable: boolean };

/**
 * One of the Park's lists as its section; someone who may edit gets a pencil beside its title that puts its entries in
 * place of `view`, to add, change and remove them, and to reorder them when `reorderable`.
 */
function ListSection<T extends Record<string, string | null | Array<MemberDraft>>>({
    action,
    version,
    title,
    entries,
    editable,
    view,
    className,
    ...editing
}: {
    action: string;
    version: string;
    title: string;
    entries: ReadonlyArray<T>;
    editable: boolean;
    view: React.ReactNode;
    className?: string;
} & Pick<
    EntriesEditorProps<T>,
    'list' | 'fact' | 'entryName' | 'addLabel' | 'reorderable' | 'keepOne' | 'blank' | 'summarise' | 'fields'
>) {
    const hydrated = useHydrated();
    const { whenAccepted } = useTermsGate();
    const { submit, errors, setErrors, processing: busy } = useTermsSubmission(action);
    const { data, discard } = useTermsDraft(action);
    const pencil = useRef<HTMLButtonElement>(null);
    const [baseVersion, setBaseVersion] = useState<string | null>(null);
    const draft = data?.[editing.list];
    const wasEditing = useRef(false);
    useEffect(() => {
        if (wasEditing.current && baseVersion === null) pencil.current?.focus();
        wasEditing.current = baseVersion !== null;
    }, [baseVersion]);
    const stop = () => {
        discard();
        setErrors({});
        setBaseVersion(null);
    };
    const save = (payload: Parameters<typeof submit>[0]) =>
        submit(payload, {
            preserveScroll: true,
            onSuccess: stop,
        });
    useEffect(() => {
        const savedVersion = draftText(data, 'version');
        if (editable && savedVersion) setBaseVersion(savedVersion);
    }, [data, editable]);
    useResumeTermsDraft(action, save);
    return (
        <Section
            title={title}
            count={entries.length}
            className={className}
            action={
                editable
                && hydrated
                && baseVersion === null && (
                    <Pencil
                        ref={pencil}
                        label={`Edit ${title}`}
                        onClick={() => whenAccepted(() => setBaseVersion(version))}
                        className={headingPencil}
                    />
                )
            }
        >
            {baseVersion === null ? (
                view
            ) : (
                <EntriesEditor
                    {...editing}
                    label={`Edit the ${title}`}
                    entries={entries}
                    draft={Array.isArray(draft) ? (draft as Array<T>) : undefined}
                    errors={errors}
                    setErrors={setErrors}
                    busy={busy}
                    onSave={next => {
                        if (busy) return;
                        save({ version: baseVersion, [editing.list]: next });
                    }}
                    onCancel={stop}
                />
            )}
        </Section>
    );
}

/** An Area being edited: one of the Park's, with its ID, or added since, without. */
type AreaDraft = Pick<AreaResource, 'name'> & { id?: string };

/** The Park's Areas as chips; someone who may edit gets a pencil to add, rename and remove them in place. */
export function ParkAreas({
    park,
    parkParam,
    className,
    ...edit
}: SectionEdit & { park: Pick<ParkResource, 'areas'>; className?: string }) {
    return (
        <ListSection<AreaDraft>
            {...edit}
            action={change_areas.url({ park: parkParam })}
            title="Areas"
            entries={park.areas}
            className={className}
            view={
                park.areas.length === 0 ? (
                    <EmptyNote>No Areas yet.</EmptyNote>
                ) : (
                    <ul className="flex flex-wrap gap-1.5">
                        {park.areas.map(area => (
                            <li key={area.id} className={cn(compactText, 'rounded-md border bg-muted px-2 py-0.5')}>
                                {area.name}
                            </li>
                        ))}
                    </ul>
                )
            }
            list="areas"
            fact="areas"
            entryName={position => `Area ${position}`}
            addLabel="Add an Area"
            reorderable={false}
            blank={() => ({ name: '' })}
            summarise={area => area.name}
            fields={(area, set, name) => (
                <Field name={name('name')} className={entryField}>
                    <FieldLabel>Name</FieldLabel>
                    <Input
                        type="text"
                        autoComplete="off"
                        value={area.name}
                        onChange={event => set({ ...area, name: event.target.value })}
                    />
                    <FieldError />
                </Field>
            )}
        />
    );
}

/** `words`, then the Partial Date when known, e.g. "Closed, 2009". */
const dated = (words: string, date: PartialDate | null) => (date ? `${words}, ${partialDateName(date)}` : words);

/** A history's entries, by position. */
const historyEntry = (position: number) => `entry ${position}`;

/** An Occurrence being edited: one of the Event's, with its ID, or added since, without. */

/** An Event's Occurrences, with their dates; someone who may edit gets a pencil to add, change and remove them. */
export function EventOccurrences({
    event,
    parkMembers,
    ...edit
}: Omit<SectionEdit, 'parkParam'> & {
    event: Pick<EventResource, 'id' | 'occurrences'>;
    parkMembers: ReadonlyArray<OccurrenceMemberResource>;
    className?: string;
}) {
    const memberName = (id: string) => parkMembers.find(record => record.id === id)?.name ?? 'Unknown';
    return (
        <ListSection<OccurrenceDraft>
            {...edit}
            action={change_occurrences.url({ event: event.id })}
            title="Occurrences"
            entries={event.occurrences.map(({ id, start, end, members }) => ({
                id,
                start,
                end,
                members: members.map(({ kind, id }) => ({ kind, id })),
            }))}
            view={<OccurrenceTable occurrences={event.occurrences} />}
            list="occurrences"
            fact="occurrences"
            entryName={position => `Occurrence ${position}`}
            addLabel="Add an Occurrence"
            // Saved in the order shown, so it's theirs to set. See ADR 0012
            reorderable
            blank={() => ({ start: null, end: null, members: [] })}
            summarise={({ start, end, members }) => {
                const dates = [start, end].map(date => (date ? partialDateName(date) : 'no date')).join(' to ');
                const names = members.map(member => memberName(member.id)).sort();
                return names.length === 0 ? dates : `${dates}: ${names.join(', ')}`;
            }}
            fields={(occurrence, set, name) => (
                <>
                    <Field name={name('start')} className={entryField}>
                        <FieldLabel>Start</FieldLabel>
                        <PartialDatePicker
                            value={occurrence.start}
                            onValueChange={start => set({ ...occurrence, start })}
                        />
                        <FieldError />
                    </Field>
                    <Field name={name('end')} className={entryField}>
                        <FieldLabel>End (optional)</FieldLabel>
                        <PartialDatePicker value={occurrence.end} onValueChange={end => set({ ...occurrence, end })} />
                        <FieldError />
                    </Field>
                    <div className="basis-full">
                        <MemberPicker
                            value={occurrence.members}
                            options={parkMembers}
                            onValueChange={members => set({ ...occurrence, members })}
                        />
                        <Field name={name('members')} className="empty:hidden">
                            <FieldError />
                        </Field>
                    </div>
                    {/* A refusal of the Occurrence itself, e.g. one removed since */}
                    <Field name={name('id')} className="basis-full empty:hidden">
                        <FieldError />
                    </Field>
                </>
            )}
        />
    );
}

function OccurrenceTable({ occurrences }: { occurrences: EventResource['occurrences'] }) {
    if (occurrences.length === 0) return <EmptyNote>No Occurrences yet.</EmptyNote>;
    return (
        <table className={dataTable}>
            <thead>
                <tr>
                    <th>Start</th>
                    <th>End</th>
                    <th>Members</th>
                </tr>
            </thead>
            <tbody>
                {occurrences.map(occurrence => (
                    <tr key={occurrence.id} className="align-top">
                        <td>
                            <PartialDateText value={occurrence.start} />
                        </td>
                        <td>
                            <PartialDateText value={occurrence.end} />
                        </td>
                        <td>
                            {occurrence.members.length === 0 ? (
                                <span className="text-muted-foreground">None</span>
                            ) : (
                                <ul className="grid gap-2">
                                    {occurrence.members.map(member => (
                                        <li key={member.id}>
                                            <Link
                                                href={recordReviews[member.kind].recordUrl(member)}
                                                className={cn(textLink, touchTarget)}
                                            >
                                                {member.name}
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </td>
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

export function ParkOperatorHistory({
    park,
    operators,
    parkParam,
    ...edit
}: SectionEdit & {
    park: Pick<ParkResource, 'operator_history'>;
    operators: ReadonlyArray<OperatorRefResource>;
    className?: string;
}) {
    const operatorName = (id: string | null) =>
        operators.find(operator => operator.id === id)?.name
        ?? park.operator_history.find(entry => entry.operator.id === id)?.operator.name
        ?? 'No Operator';
    return (
        <ListSection<OperatorDraft>
            {...edit}
            action={change_operator_history.url({ park: parkParam })}
            title="Operator History"
            entries={park.operator_history.map(({ operator, took_over }) => ({ operator: operator.id, took_over }))}
            view={
                <HistoryTable
                    headings={['Operator', 'From']}
                    rows={park.operator_history.map(({ operator, took_over }) => [
                        <Link key="operator" href={operatorUrl(operator)} className={cn(textLink, touchTarget)}>
                            {operator.name}
                        </Link>,
                        took_over,
                    ])}
                    empty="No Operator History yet."
                />
            }
            list="operator_history"
            fact="operator_history"
            entryName={historyEntry}
            addLabel="Add an entry"
            // Histories keep the order saved, so it's theirs to set. See ADR 0010
            reorderable
            blank={() => ({ operator: null, took_over: null })}
            summarise={entry => dated(operatorName(entry.operator), entry.took_over)}
            fields={(entry, set, name) => (
                <>
                    <Field name={name('operator')} className={entryField}>
                        <FieldLabel>Operator</FieldLabel>
                        <OptionalRecordSelect
                            records={operators}
                            emptyLabel="Choose an Operator"
                            value={entry.operator}
                            onValueChange={operator => set({ ...entry, operator })}
                        />
                        <FieldError />
                    </Field>
                    <Field name={name('took_over')} className={entryField}>
                        <FieldLabel>From</FieldLabel>
                        <PartialDatePicker
                            value={entry.took_over}
                            onValueChange={took_over => set({ ...entry, took_over })}
                        />
                        <FieldError />
                    </Field>
                </>
            )}
        />
    );
}

export function ParkStatusHistory({
    park,
    parkParam,
    ...edit
}: SectionEdit & { park: Pick<ParkResource, 'status_history'> }) {
    return (
        <StatusHistory
            {...edit}
            entries={park.status_history}
            action={change_status_history.url({ park: parkParam })}
        />
    );
}

export function StatusHistory({
    entries,
    ...edit
}: Omit<SectionEdit, 'parkParam'> & {
    entries: ReadonlyArray<StatusDraft>;
    action: string;
    className?: string;
}) {
    return (
        <ListSection<StatusDraft>
            {...edit}
            title="Status History"
            entries={entries}
            view={
                <HistoryTable
                    headings={['Status', 'From']}
                    rows={entries
                        .filter(
                            (entry): entry is { status: ParkStatus; began: PartialDate | null } =>
                                entry.status !== null,
                        )
                        .map(entry => [<StatusName key="status" status={entry.status} />, entry.began])}
                    empty="No Status History yet."
                />
            }
            list="status_history"
            fact="status"
            entryName={historyEntry}
            addLabel="Add an entry"
            // Histories keep the order saved, so it's theirs to set. See ADR 0010
            reorderable
            blank={() => ({ status: null, began: null })}
            summarise={entry => dated(entry.status ? statusName(entry.status) : 'No Status', entry.began)}
            fields={(entry, set, name) => (
                <>
                    <Field name={name('status')} className={entryField}>
                        <FieldLabel>Status</FieldLabel>
                        <StatusSelect value={entry.status} onValueChange={status => set({ ...entry, status })} />
                        <FieldError />
                    </Field>
                    <Field name={name('began')} className={entryField}>
                        <FieldLabel>From</FieldLabel>
                        <PartialDatePicker value={entry.began} onValueChange={began => set({ ...entry, began })} />
                        <FieldError />
                    </Field>
                </>
            )}
        />
    );
}

export function ParkNameHistory({
    park,
    parkParam,
    ...edit
}: SectionEdit & { park: Pick<ParkResource, 'name_history'> }) {
    return (
        <NameHistory
            {...edit}
            entries={park.name_history}
            action={change_name_history.url({ park: parkParam })}
            recordType="Park"
        />
    );
}

export function NameHistory({
    entries,
    recordType,
    ...edit
}: Omit<SectionEdit, 'parkParam'> & {
    entries: ReadonlyArray<NameHistoryEntryResource>;
    recordType: string;
    action: string;
    className?: string;
}) {
    return (
        <ListSection<NameHistoryEntryResource>
            {...edit}
            title="Name History"
            entries={entries}
            view={
                <HistoryTable
                    headings={['Name', 'First used']}
                    rows={entries.map(entry => [entry.name, entry.first_used])}
                    empty="No Name History yet."
                />
            }
            list="name_history"
            fact="name"
            entryName={historyEntry}
            addLabel="Add an entry"
            // Histories keep the order saved, so it's theirs to set. See ADR 0010
            reorderable
            // Its last entry is its name. See ADR 0018
            keepOne={`${recordType === 'Event' ? 'An' : 'A'} ${recordType} needs a name, so its last one can’t be removed.`}
            blank={() => ({ name: '', first_used: null })}
            summarise={entry => dated(entry.name, entry.first_used)}
            fields={(entry, set, name) => (
                <>
                    <Field name={name('name')} className={entryField}>
                        <FieldLabel>Name</FieldLabel>
                        <Input
                            type="text"
                            autoComplete="off"
                            value={entry.name}
                            onChange={event => set({ ...entry, name: event.target.value })}
                        />
                        <FieldError />
                    </Field>
                    <Field name={name('first_used')} className={entryField}>
                        <FieldLabel>First used</FieldLabel>
                        <PartialDatePicker
                            value={entry.first_used}
                            onValueChange={first_used => set({ ...entry, first_used })}
                        />
                        <FieldError />
                    </Field>
                </>
            )}
        />
    );
}
