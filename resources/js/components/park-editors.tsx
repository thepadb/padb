import { Form as BaseForm } from '@base-ui/react/form';
import { router } from '@inertiajs/react';
import { PencilIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { CountryCombobox } from '@/components/country-combobox';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { countryName } from '@/lib/country';
import { useHydrated } from '@/lib/use-hydrated';

export function ParkForm({
    action,
    label,
    onSuccess,
    cancel,
    children,
}: {
    action: string;
    label: string;
    onSuccess?: () => void;
    cancel?: () => void;
    children: ReactNode;
}) {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);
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
                router.post(action, data, {
                    preserveScroll: !!cancel,
                    onStart: () => setProcessing(true),
                    onFinish: () => setProcessing(false),
                    onError: setErrors,
                    onSuccess: () => {
                        setErrors({});
                        onSuccess?.();
                    },
                });
            }}
        >
            {children}
            {errors.save && (
                <p role="alert" className="text-destructive">
                    {errors.save}
                </p>
            )}
            <div className="flex gap-2">
                {hydrated && (
                    <Button type="submit" disabled={processing}>
                        Save
                    </Button>
                )}
                {cancel && (
                    <Button type="button" variant="outline" onClick={cancel}>
                        Cancel
                    </Button>
                )}
            </div>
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
        <Field name="country">
            <FieldLabel>{label}</FieldLabel>
            <CountryCombobox name="country" defaultValue={initial} inputRef={input} />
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
            >
                <input type="hidden" name="operation" value={editing} />
                <input type="hidden" name="version" value={version} />
                <del className="text-muted-foreground">Currently {name}</del>
                <ParkNameField label={editing === 'rename' ? 'New name' : 'Name'} initial={name} focus />
                {editing === 'correct' && firstUsed && <input type="hidden" name="first_used" value={firstUsed} />}
            </ParkForm>
        </div>
    );
}

export function ParkCountryEditor({
    action,
    country,
    version,
    canEdit,
}: {
    action: string;
    country: string;
    version: string;
    canEdit: boolean;
}) {
    const hydrated = useHydrated();
    const [editing, setEditing] = useState(false);
    const [baseVersion, setBaseVersion] = useState(version);
    const button = useRef<HTMLButtonElement>(null);
    const close = () => {
        setEditing(false);
        button.current?.focus();
    };
    return (
        <>
            <div className="flex items-center gap-1">
                <span>{countryName(country)}</span>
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
                            else {
                                setBaseVersion(version);
                                setEditing(true);
                            }
                        }}
                    >
                        <PencilIcon aria-hidden="true" />
                    </Button>
                )}
            </div>
            {canEdit && editing && (
                <ParkForm label="Change the country" action={action} onSuccess={close} cancel={close}>
                    <input type="hidden" name="version" value={baseVersion} />
                    <del className="text-muted-foreground">Currently {countryName(country)}</del>
                    <ParkCountryField label="New country" initial={country} focus />
                </ParkForm>
            )}
        </>
    );
}
