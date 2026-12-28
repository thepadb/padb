import { Form as BaseForm } from '@base-ui/react/form';
import { PencilIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { cn } from 'cn';
import { CountryCombobox } from '@/components/country-combobox';
import { PartialDatePicker } from '@/components/partial-date-picker';
import { SaveButtons } from '@/components/save-buttons';
import { StatusSelect } from '@/components/status-select';
import {
    draftText,
    useResumeTermsDraft,
    useTermsDraft,
    useTermsGate,
    useTermsSubmission,
} from '@/components/terms-gate';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { ParkStatus, StatusHistoryEntryResource } from '@/generated/types';
import { countryName } from '@/lib/country';
import { useHydrated } from '@/lib/use-hydrated';

export function ParkForm({
    action,
    label,
    onSuccess,
    cancel,
    optionalDate,
    transform,
    children,
}: {
    action: string;
    label: string;
    onSuccess?: () => void;
    cancel?: () => void;
    optionalDate?: string;
    transform?: (
        data: Record<string, FormDataEntryValue>,
    ) => Parameters<ReturnType<typeof useTermsSubmission>['submit']>[0];
    children: ReactNode;
}) {
    const { submit, errors, processing } = useTermsSubmission(action);
    const { discard } = useTermsDraft(action);
    const save = (data: Parameters<typeof submit>[0]) =>
        submit(data, {
            preserveScroll: !!cancel,
            onSuccess: () => {
                discard();
                onSuccess?.();
            },
        });
    useResumeTermsDraft(action, save);
    return (
        <BaseForm
            aria-label={label}
            className="grid w-full max-w-sm gap-4"
            errors={errors}
            noValidate
            onSubmit={event => {
                event.preventDefault();
                if (processing) return;
                const data = Object.fromEntries(new FormData(event.currentTarget));
                if (optionalDate && data[optionalDate] === '') delete data[optionalDate];
                save(transform ? transform(data) : data);
            }}
        >
            {children}
            <SaveButtons failure={errors.save} busy={processing} onCancel={cancel} />
        </BaseForm>
    );
}

export function ParkNameField({
    label = 'Name',
    initial,
    focus,
}: {
    label?: string;
    initial?: string;
    focus?: boolean;
}) {
    const input = useRef<HTMLInputElement>(null);
    useEffect(() => {
        if (focus) input.current?.focus();
    }, [focus]);
    return (
        <Field name="name">
            <FieldLabel>{label}</FieldLabel>
            <Input name="name" ref={input} defaultValue={initial} />
            <FieldError />
        </Field>
    );
}

export function ParkCountryField({
    label = 'Country',
    initial,
    focus,
    clearable,
}: {
    label?: string;
    initial?: string;
    focus?: boolean;
    clearable?: boolean;
}) {
    const input = useRef<HTMLInputElement>(null);
    useEffect(() => {
        if (focus) input.current?.focus();
    }, [focus]);
    return (
        <Field name="country">
            <FieldLabel>{label}</FieldLabel>
            <CountryCombobox name="country" defaultValue={initial} inputRef={input} clearable={clearable} />
            <FieldError />
        </Field>
    );
}

export type NameEdit = 'choose' | 'rename' | 'correct' | null;

export function NameEditButton({
    editing,
    open,
    button,
}: {
    editing: NameEdit;
    open: () => void;
    button: React.Ref<HTMLButtonElement>;
}) {
    const hydrated = useHydrated();
    return (
        hydrated && (
            <Button
                ref={button}
                type="button"
                variant="ghost"
                size="icon"
                className="size-11 lg:size-8"
                aria-label="Edit name"
                aria-expanded={editing !== null}
                onClick={open}
            >
                <PencilIcon aria-hidden="true" />
            </Button>
        )
    );
}

export function ParkNameEditor({
    action,
    name,
    firstUsed,
    version,
    editing,
    choose,
    close,
}: {
    action: string;
    name: string;
    firstUsed: string | null;
    version: string;
    editing: NonNullable<NameEdit>;
    choose: (edit: NameEdit) => void;
    close: () => void;
}) {
    const { data } = useTermsDraft(action);
    const firstChoice = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        if (editing === 'choose') firstChoice.current?.focus();
    }, [editing]);
    if (editing === 'choose') {
        return (
            <div className="mt-3 space-y-2">
                <p>How did the name change?</p>
                <div className="flex flex-wrap gap-2">
                    <Button ref={firstChoice} variant="outline" onClick={() => choose('rename')}>
                        It was renamed
                    </Button>
                    <Button variant="outline" onClick={() => choose('correct')}>
                        Fix a mistake
                    </Button>
                    <Button variant="ghost" onClick={close}>
                        Cancel
                    </Button>
                </div>
            </div>
        );
    }
    return (
        <div className="mt-3">
            <ParkForm
                key={editing}
                label={editing === 'rename' ? 'Rename' : 'Fix the name'}
                action={action}
                onSuccess={close}
                cancel={close}
                optionalDate="first_used"
            >
                <input type="hidden" name="operation" value={editing} />
                <input type="hidden" name="version" value={version} />
                <del className="text-muted-foreground">Currently {name}</del>
                <ParkNameField
                    label={editing === 'rename' ? 'New name' : 'Name'}
                    initial={draftText(data, 'name') ?? name}
                    focus
                />
                <Field name="first_used">
                    <FieldLabel>First used</FieldLabel>
                    <PartialDatePicker
                        name="first_used"
                        defaultValue={
                            data ? (draftText(data, 'first_used') ?? null) : editing === 'correct' ? firstUsed : null
                        }
                    />
                    <FieldError />
                </Field>
            </ParkForm>
        </div>
    );
}

export function Pencil({
    label,
    onClick,
    ref,
    className,
    expanded,
}: {
    label: string;
    onClick: () => void;
    ref: React.Ref<HTMLButtonElement>;
    className?: string;
    expanded?: boolean;
}) {
    return (
        <Button
            ref={ref}
            type="button"
            variant="ghost"
            size="icon"
            aria-label={label}
            aria-expanded={expanded}
            onClick={onClick}
            className={cn('size-11 shrink-0 lg:size-8', className)}
        >
            <PencilIcon aria-hidden="true" />
        </Button>
    );
}

export function useParkStatusEditor({
    action,
    current,
    line,
    version,
    editable,
}: {
    action: string;
    current?: StatusHistoryEntryResource;
    line: string | null;
    version: string;
    editable: boolean;
}) {
    const hydrated = useHydrated();
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState<'choose' | 'add' | 'fix' | null>(null);
    const [baseVersion, setBaseVersion] = useState(version);
    const [status, setStatus] = useState<StatusHistoryEntryResource['status'] | null>(null);
    const pencil = useRef<HTMLButtonElement>(null);
    const firstChoice = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        const operation = draftText(data, 'operation');
        if (operation === 'add' || operation === 'fix') {
            setBaseVersion(draftText(data, 'version') ?? version);
            setStatus((draftText(data, 'status') as ParkStatus | undefined) ?? null);
            setEditing(operation);
        }
    }, [data, version]);
    useEffect(() => {
        if (editing === 'choose') firstChoice.current?.focus();
    }, [editing]);
    const close = () => {
        discard();
        setEditing(null);
        pencil.current?.focus();
    };
    const choose = (operation: 'add' | 'fix') => {
        setStatus(operation === 'fix' ? (current?.status ?? null) : null);
        setEditing(operation);
    };
    return {
        action: editable && hydrated && (
            <Pencil
                ref={pencil}
                label="Edit Status"
                className="-my-2 lg:-my-1.5"
                expanded={editing !== null}
                onClick={() => {
                    if (editing) close();
                    else
                        whenAccepted(() => {
                            setBaseVersion(version);
                            setEditing('choose');
                        });
                }}
            />
        ),
        editor:
            editable && editing === 'choose' ? (
                <fieldset className="mt-4 grid gap-3 rounded-md border p-4">
                    <legend className="px-1 text-sm font-medium">How did the Status change?</legend>
                    <div className="flex flex-wrap gap-2">
                        <Button ref={firstChoice} variant="outline" onClick={() => choose('add')}>
                            The Status changed
                        </Button>
                        <Button variant="outline" onClick={() => choose('fix')}>
                            Fix the current one
                        </Button>
                        <Button variant="ghost" onClick={close}>
                            Cancel
                        </Button>
                    </div>
                </fieldset>
            ) : editable && editing ? (
                <div className="mt-3">
                    <ParkForm
                        key={editing}
                        action={action}
                        label={editing === 'add' ? 'Change the Status' : 'Fix the Status'}
                        cancel={close}
                        onSuccess={close}
                        optionalDate="began"
                    >
                        <input type="hidden" name="operation" value={editing} />
                        <input type="hidden" name="version" value={baseVersion} />
                        {line && <del className="text-muted-foreground">Currently {line}</del>}
                        <Field name="status">
                            <FieldLabel>{editing === 'add' ? 'New Status' : 'Status'}</FieldLabel>
                            <StatusSelect name="status" value={status} onValueChange={setStatus} autoFocus />
                            {editing === 'add' && (
                                <FieldDescription>
                                    Adds it to the Status History, after the current one.
                                </FieldDescription>
                            )}
                            <FieldError />
                        </Field>
                        <Field name="began">
                            <FieldLabel>From</FieldLabel>
                            <PartialDatePicker
                                name="began"
                                defaultValue={
                                    data
                                        ? (draftText(data, 'began') ?? null)
                                        : editing === 'fix'
                                          ? current?.began
                                          : null
                                }
                            />
                            <FieldError />
                        </Field>
                    </ParkForm>
                </div>
            ) : null,
    };
}

export function ParkCountryEditor({
    action,
    country,
    version,
    canEdit,
    clearable,
}: {
    action: string;
    country: string | null;
    version: string;
    canEdit: boolean;
    clearable?: boolean;
}) {
    const hydrated = useHydrated();
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [baseVersion, setBaseVersion] = useState(version);
    const button = useRef<HTMLButtonElement>(null);
    const label = country === null ? 'Unknown' : countryName(country);
    useEffect(() => {
        if (data) {
            setBaseVersion(draftText(data, 'version') ?? version);
            setEditing(true);
        }
    }, [data, version]);
    const close = () => {
        discard();
        setEditing(false);
        button.current?.focus();
    };
    return (
        <>
            <div className="flex items-center gap-1">
                <span className={country === null ? 'text-muted-foreground italic' : undefined}>{label}</span>
                {canEdit && hydrated && (
                    <Button
                        ref={button}
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="size-11 lg:size-8"
                        aria-label="Edit country"
                        aria-expanded={editing}
                        onClick={() => {
                            if (editing) close();
                            else
                                whenAccepted(() => {
                                    setBaseVersion(version);
                                    setEditing(true);
                                });
                        }}
                    >
                        <PencilIcon aria-hidden="true" />
                    </Button>
                )}
            </div>
            {canEdit && editing && (
                <ParkForm label="Change the country" action={action} onSuccess={close} cancel={close}>
                    <input type="hidden" name="version" value={baseVersion} />
                    <del className="text-muted-foreground">Currently {label}</del>
                    <ParkCountryField
                        label="New country"
                        initial={data ? draftText(data, 'country') : (country ?? undefined)}
                        clearable={clearable}
                        focus
                    />
                </ParkForm>
            )}
        </>
    );
}
