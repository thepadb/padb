// Editing a Park's own facts in place on its sheet: each has a pencil, and editing shows the current value struck
// through beside the new one. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type { Park } from '@padb/api-client';
import type { ParkUpdate } from '@padb/api-client/internal';
import { useRouter } from '@tanstack/react-router';
import { PencilIcon } from 'lucide-react';
import type * as React from 'react';
import { useEffect, useRef, useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { RecordName } from '@/components/sheet';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { countryName } from '@/lib/country';
import { updatePark } from '@/lib/park-edit';
import { type NameChange, nameHistoryAfter, type ParkErrors } from '@/lib/park-save';
import type { PartialDate } from '@/lib/partial-date';
import { useHydrated } from '@/lib/use-hydrated';

/** The pencil beside a fact, shown only to someone who may edit it, and only once hydrated. */
function Pencil({ label, onClick, ref }: { label: string; onClick: () => void; ref: React.Ref<HTMLButtonElement> }) {
    return (
        <Button ref={ref} variant="ghost" aria-label={label} onClick={onClick} className="w-11 shrink-0 px-0 lg:w-8">
            <PencilIcon aria-hidden="true" />
        </Button>
    );
}

/**
 * Editing one of the Park `id`'s facts: whether it is being edited (and how), and saving it. Saving reloads the page's
 * data so the sheet shows the change, or keeps the errors to show. When editing ends, focus goes back to the pencil, so
 * it is never dropped to the page.
 */
function useFactEditor<T>(id: string) {
    const router = useRouter();
    const hydrated = useHydrated();
    const [editing, setEditing] = useState<T | null>(null);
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
    const save = async (update: ParkUpdate) => {
        setBusy(true);
        try {
            const found = await updatePark({ data: { id, update } });
            if (found) return setErrors(found);
            await router.invalidate();
            stop();
        } finally {
            setBusy(false);
        }
    };
    return { hydrated, editing, setEditing, pencil, errors, busy, stop, save };
}

/** The current value, struck through, beside the field for the new one. */
function Replacing({ current, children }: { current: string; children: React.ReactNode }) {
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

const nameLabels: Record<NameChange, string> = { renamed: 'New name', fix: 'Name' };

/**
 * The Park's name as the page's `h1`, with its status line under it. Someone who may edit gets a pencil asking how the
 * name changed: "It was renamed" adds a Name History entry, "Fix a mistake" corrects the last one. See ADR 0018
 */
export function ParkName({
    park,
    line,
    editable,
    className,
}: {
    park: Pick<Park, 'id' | 'name' | 'name_history'>;
    line: string | null;
    editable: boolean;
    className?: string;
}) {
    const { hydrated, editing, setEditing, pencil, errors, busy, stop, save } = useFactEditor<'choosing' | NameChange>(
        park.id,
    );
    const last = park.name_history.at(-1);
    const [firstUsed, setFirstUsed] = useState<PartialDate | null>(null);
    const choose = (change: NameChange) => {
        setFirstUsed(change === 'fix' ? (last?.first_used ?? null) : null);
        setEditing(change);
    };
    return (
        <RecordName
            name={park.name}
            line={line}
            className={className}
            action={
                // Only once hydrated: pressed before then, it would do nothing
                editable
                && hydrated
                && editing === null && <Pencil ref={pencil} label="Edit name" onClick={() => setEditing('choosing')} />
            }
        >
            {editing === 'choosing' && (
                <fieldset className="mt-4 grid gap-3 rounded-md border p-4">
                    <legend className="px-1 text-sm font-medium">How did the name change?</legend>
                    <div className="flex flex-wrap gap-2">
                        <Button variant="outline" autoFocus onClick={() => choose('renamed')}>
                            It was renamed
                        </Button>
                        <Button variant="outline" onClick={() => choose('fix')}>
                            Fix a mistake
                        </Button>
                        <Button variant="ghost" onClick={stop}>
                            Cancel
                        </Button>
                    </div>
                </fieldset>
            )}
            {(editing === 'renamed' || editing === 'fix') && (
                <Form
                    aria-label={editing === 'renamed' ? 'Rename' : 'Fix the name'}
                    errors={errors}
                    noValidate
                    className="mt-4 grid gap-4 rounded-md border p-4"
                    onFormSubmit={async (values: Record<string, unknown>) => {
                        const entry = { name: String(values.name ?? ''), first_used: firstUsed };
                        await save({ name_history: nameHistoryAfter(park.name_history, editing, entry) });
                    }}
                >
                    <Field name="name">
                        <FieldLabel>{nameLabels[editing]}</FieldLabel>
                        <Replacing current={park.name}>
                            <Input type="text" defaultValue={park.name} autoFocus autoComplete="off" />
                        </Replacing>
                        {editing === 'renamed' && (
                            <FieldDescription>Adds it to the Name History, after the current name.</FieldDescription>
                        )}
                        <FieldError />
                    </Field>
                    <Field name="first_used">
                        <FieldLabel>First used</FieldLabel>
                        <PartialDatePicker value={firstUsed} onValueChange={setFirstUsed} />
                    </Field>
                    <SaveButtons failure={errors.failure} busy={busy} onCancel={stop} />
                </Form>
            )}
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
