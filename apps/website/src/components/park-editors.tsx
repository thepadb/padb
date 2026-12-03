// Editing a Park's own facts in place on its sheet: each has a pencil, and editing shows the current value struck
// through beside the new one. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type { Park } from '@padb/api-client';
import type { ParkUpdate } from '@padb/api-client/internal';
import { useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { PencilIcon } from 'lucide-react';
import type * as React from 'react';
import { useEffect, useRef, useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { StatusSelect } from '@/components/status-select';
import { RecordName } from '@/components/sheet';
import { useTermsGate } from '@/components/terms-gate';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { countryName } from '@/lib/country';
import { updatePark } from '@/lib/park-edit';
import {
    type HistoryChange,
    historyAfter,
    type ParkErrors,
    type StatusDraft,
    statusHistoryOf,
    termsOutdated,
} from '@/lib/park-save';
import type { PartialDate } from '@/lib/partial-date';
import { useHydrated } from '@/lib/use-hydrated';

/** The pencil beside a fact, shown only to someone who may edit it, and only once hydrated. */
export function Pencil({
    label,
    onClick,
    ref,
    className,
}: {
    label: string;
    onClick: () => void;
    ref: React.Ref<HTMLButtonElement>;
    className?: string;
}) {
    return (
        <Button
            ref={ref}
            variant="ghost"
            aria-label={label}
            onClick={onClick}
            className={cn('w-11 shrink-0 px-0 lg:w-8', className)}
        >
            <PencilIcon aria-hidden="true" />
        </Button>
    );
}

/**
 * Editing one of the Park `id`'s facts: whether it is being edited (and how), and saving it. Saving reloads the page's
 * data so the sheet shows the change, or its notice that the change awaits review, or keeps the errors to show. When editing ends, focus goes back to the pencil, so
 * it is never dropped to the page. A Contributor on old contributor terms is asked to accept the current ones first,
 * on starting or on saving, then carries on from there with their edit as it was. See ADR 0013
 */
export function useFactEditor<T>(id: string) {
    const router = useRouter();
    const hydrated = useHydrated();
    const terms = useTermsGate();
    const [editing, setEditingNow] = useState<T | null>(null);
    const setEditing = (next: T | null) =>
        next !== null && editing === null ? terms.whenAccepted(() => setEditingNow(next)) : setEditingNow(next);
    const [errors, setErrors] = useState<ParkErrors>({});
    const [busy, setBusy] = useState(false);
    const pencil = useRef<HTMLButtonElement>(null);
    const wasEditing = useRef(false);
    useEffect(() => {
        if (wasEditing.current && editing === null) pencil.current?.focus();
        wasEditing.current = editing !== null;
    }, [editing]);
    const stop = () => {
        setErrors({});
        setEditing(null);
    };
    const save = async (update: ParkUpdate): Promise<void> => {
        setBusy(true);
        try {
            const result = await updatePark({ data: { id, update } });
            // The terms changed since the page loaded: accepting them sends this save again
            if ('errors' in result && termsOutdated(result.errors)) return terms.ask(() => save(update));
            if ('errors' in result) return setErrors(result.errors);
            // A Pending save changes nothing shown but the sheet's notice that it's awaiting review. See ADR 0013
            await router.invalidate();
            stop();
        } finally {
            setBusy(false);
        }
    };
    return { hydrated, editing, setEditing, pencil, errors, setErrors, busy, stop, save };
}

/** The current value, struck through, beside the field for the new one. */
export function Replacing({ current, children }: { current: string; children: React.ReactNode }) {
    return (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <del className="text-muted-foreground">
                <span className="sr-only">Currently </span>
                {current}
            </del>
            <div className="min-w-0 flex-1 basis-56">{children}</div>
        </div>
    );
}

/** Asks which of two kinds of change someone is making, e.g. "It was renamed" or "Fix a mistake". */
function ChangeChoice({
    legend,
    choices,
    onCancel,
}: {
    legend: string;
    choices: Array<[label: string, choose: () => void]>;
    onCancel: () => void;
}) {
    return (
        <fieldset className="mt-4 grid gap-3 rounded-md border p-4">
            <legend className="px-1 text-sm font-medium">{legend}</legend>
            <div className="flex flex-wrap gap-2">
                {choices.map(([label, choose], position) => (
                    <Button key={label} variant="outline" autoFocus={position === 0} onClick={choose}>
                        {label}
                    </Button>
                ))}
                <Button variant="ghost" onClick={onCancel}>
                    Cancel
                </Button>
            </div>
        </fieldset>
    );
}

/** A pencil beside the name or the status line, kept from shifting the line's height. */
const inlinePencil = '-my-2 lg:-my-1.5';

/**
 * Changing one of the Park's histories from a pencil that asks how it changed: an entry was added after the others, or
 * the last one was wrong. `start` readies the form for the change chosen; `form` is shown once one is.
 */
function useHistoryChange(
    id: string,
    editable: boolean,
    {
        pencil: pencilLabel,
        pencilClassName,
        legend,
        choices,
        start,
    }: {
        pencil: string;
        pencilClassName?: string;
        legend: string;
        choices: Record<HistoryChange, string>;
        start: (change: HistoryChange) => void;
    },
) {
    const fact = useFactEditor<'choosing' | HistoryChange>(id);
    const choose = (change: HistoryChange) => {
        start(change);
        fact.setEditing(change);
    };
    // Only once hydrated: pressed before then, it would do nothing
    const action = editable && fact.hydrated && fact.editing === null && (
        <Pencil
            ref={fact.pencil}
            label={pencilLabel}
            onClick={() => fact.setEditing('choosing')}
            className={pencilClassName}
        />
    );
    const choice = fact.editing === 'choosing' && (
        <ChangeChoice
            legend={legend}
            choices={[
                [choices.add, () => choose('add')],
                [choices.fix, () => choose('fix')],
            ]}
            onCancel={fact.stop}
        />
    );
    const change = fact.editing === 'choosing' ? null : fact.editing;
    return { ...fact, action, choice, change };
}

/** The form for a change to a history, below the fact it changes, then Save and Cancel. */
function ChangeForm({
    label,
    editor,
    onSubmit,
    children,
}: {
    label: string;
    editor: Pick<ReturnType<typeof useFactEditor>, 'errors' | 'busy' | 'stop'>;
    onSubmit: (values: Record<string, unknown>) => Promise<unknown>;
    children: React.ReactNode;
}) {
    return (
        <Form
            aria-label={label}
            errors={editor.errors}
            noValidate
            className="mt-4 grid gap-4 rounded-md border p-4"
            onFormSubmit={onSubmit}
        >
            {children}
            <SaveButtons failure={editor.errors.failure} busy={editor.busy} onCancel={editor.stop} />
        </Form>
    );
}

const nameForms: Record<HistoryChange, { label: string; name: string }> = {
    add: { label: 'Rename', name: 'New name' },
    fix: { label: 'Fix the name', name: 'Name' },
};

/**
 * Someone who may edit gets a pencil beside the name asking how it changed: "It was renamed" adds a Name History entry,
 * "Fix a mistake" corrects the last one. See ADR 0018
 */
function useNameEditor(park: Pick<Park, 'id' | 'name' | 'name_history'>, editable: boolean) {
    const [firstUsed, setFirstUsed] = useState<PartialDate | null>(null);
    const editor = useHistoryChange(park.id, editable, {
        pencil: 'Edit name',
        legend: 'How did the name change?',
        choices: { add: 'It was renamed', fix: 'Fix a mistake' },
        start: change => setFirstUsed(change === 'fix' ? (park.name_history.at(-1)?.first_used ?? null) : null),
    });
    const { change } = editor;
    const form = change && (
        <ChangeForm
            label={nameForms[change].label}
            editor={editor}
            onSubmit={values => {
                const entry = { name: String(values.name ?? ''), first_used: firstUsed };
                return editor.save({ name_history: historyAfter(park.name_history, change, entry) });
            }}
        >
            <Field name="name">
                <FieldLabel>{nameForms[change].name}</FieldLabel>
                <Replacing current={park.name}>
                    <Input type="text" defaultValue={park.name} autoFocus autoComplete="off" />
                </Replacing>
                {change === 'add' && (
                    <FieldDescription>Adds it to the Name History, after the current name.</FieldDescription>
                )}
                <FieldError />
            </Field>
            <Field name="first_used">
                <FieldLabel>First used</FieldLabel>
                <PartialDatePicker value={firstUsed} onValueChange={setFirstUsed} />
                <FieldError />
            </Field>
        </ChangeForm>
    );
    return {
        action: editor.action,
        editor: (
            <>
                {editor.choice}
                {form}
            </>
        ),
    };
}

const statusForms: Record<HistoryChange, { label: string; status: string }> = {
    add: { label: 'Change the Status', status: 'New Status' },
    fix: { label: 'Fix the Status', status: 'Status' },
};

/**
 * Someone who may edit gets a pencil beside the status line asking how the Status changed: "The Status changed" adds a
 * Status History entry, its Status left to choose, and "Fix the current one" replaces the last entry.
 */
function useStatusEditor(park: Pick<Park, 'id' | 'status_history'>, line: string | null, editable: boolean) {
    const [draft, setDraft] = useState<StatusDraft>({ status: null, began: null });
    const editor = useHistoryChange(park.id, editable, {
        pencil: 'Edit Status',
        pencilClassName: inlinePencil,
        legend: 'How did the Status change?',
        choices: { add: 'The Status changed', fix: 'Fix the current one' },
        start: change => setDraft((change === 'fix' && park.status_history.at(-1)) || { status: null, began: null }),
    });
    const { change } = editor;
    const form = change && (
        <ChangeForm
            label={statusForms[change].label}
            editor={editor}
            onSubmit={async () => {
                const checked = statusHistoryOf([draft]);
                if ('errors' in checked) return editor.setErrors(checked.errors);
                const [entry] = checked.history;
                return editor.save({ status_history: historyAfter(park.status_history, change, entry) });
            }}
        >
            <Field name="status">
                <FieldLabel>{statusForms[change].status}</FieldLabel>
                <Replacing current={line ?? ''}>
                    <StatusSelect
                        value={draft.status}
                        onValueChange={status => setDraft({ ...draft, status })}
                        autoFocus
                    />
                </Replacing>
                {change === 'add' && (
                    <FieldDescription>Adds it to the Status History, after the current one.</FieldDescription>
                )}
                <FieldError />
            </Field>
            <Field name="began">
                <FieldLabel>From</FieldLabel>
                <PartialDatePicker value={draft.began} onValueChange={began => setDraft({ ...draft, began })} />
                <FieldError />
            </Field>
        </ChangeForm>
    );
    return {
        action: editor.action,
        editor: (
            <>
                {editor.choice}
                {form}
            </>
        ),
    };
}

/**
 * The Park's name as the page's `h1`, with its status line under it, each with a pencil for someone who may edit them.
 */
export function ParkName({
    park,
    line,
    editable,
    className,
}: {
    park: Pick<Park, 'id' | 'name' | 'name_history' | 'status_history'>;
    line: string | null;
    editable: boolean;
    className?: string;
}) {
    const name = useNameEditor(park, editable);
    const status = useStatusEditor(park, line, editable);
    return (
        <RecordName name={park.name} line={line} className={className} action={name.action} lineAction={status.action}>
            {name.editor}
            {status.editor}
        </RecordName>
    );
}

/** The Park's country, for its row of the Details; someone who may edit gets a pencil to change it in place. */
export function ParkCountry({ park, editable }: { park: Pick<Park, 'id' | 'country'>; editable: boolean }) {
    const { hydrated, editing, setEditing, pencil, errors, busy, stop, save } = useFactEditor<true>(park.id);
    if (!editing) {
        return (
            <span className="-my-2 flex min-h-9 items-center gap-2 lg:-my-1.5">
                {countryName(park.country)}
                {editable && hydrated && <Pencil ref={pencil} label="Edit country" onClick={() => setEditing(true)} />}
            </span>
        );
    }
    return (
        <Form
            aria-label="Change the country"
            errors={errors}
            noValidate
            className="grid gap-3"
            onFormSubmit={(values: Record<string, unknown>) => save({ country: String(values.country ?? '') })}
        >
            <Field name="country">
                <FieldLabel className="sr-only">New country</FieldLabel>
                <Replacing current={countryName(park.country)}>
                    <CountryCombobox name="country" defaultValue={park.country} autoFocus />
                </Replacing>
                <FieldError />
            </Field>
            <SaveButtons failure={errors.failure} busy={busy} onCancel={stop} />
        </Form>
    );
}
