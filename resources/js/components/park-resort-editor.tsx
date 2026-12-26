import { Field as FieldPrimitive } from '@base-ui/react/field';
import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { ParkForm, Pencil } from '@/components/park-editors';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { inputBox } from '@/components/ui/input';
import { show as showResort } from '@/generated/routes/resorts';
import type { ResortLink } from '@/generated/types';
import { useHydrated } from '@/lib/use-hydrated';

export function ParkResortEditor({
    action,
    resort,
    resorts,
    version,
    editable,
}: {
    action: string;
    resort: ResortLink | null;
    resorts: Array<ResortLink>;
    version: string;
    editable: boolean;
}) {
    const hydrated = useHydrated();
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [baseVersion, setBaseVersion] = useState(version);
    const button = useRef<HTMLButtonElement>(null);
    const select = useRef<HTMLSelectElement>(null);
    useEffect(() => {
        if (editing) select.current?.focus();
    }, [editing]);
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
                {resort ? (
                    <Link
                        href={showResort.url({ resort: resort.slug ? `${resort.id}-${resort.slug}` : resort.id })}
                        className={cn(textLink, touchTarget)}
                    >
                        {resort.name}
                    </Link>
                ) : (
                    <span className={quietNote}>No Resort</span>
                )}
                {editable && hydrated && (
                    <Pencil
                        label="Edit Resort"
                        ref={button}
                        expanded={editing}
                        onClick={() => {
                            if (editing) close();
                            else
                                whenAccepted(() => {
                                    setBaseVersion(version);
                                    setEditing(true);
                                });
                        }}
                    />
                )}
            </div>
            {editable && editing && (
                <ParkForm label="Change the Resort" action={action} onSuccess={close} cancel={close}>
                    <input type="hidden" name="version" value={baseVersion} />
                    <del className="text-muted-foreground">Currently {resort?.name ?? 'No Resort'}</del>
                    <Field name="resort_id">
                        <FieldLabel>Resort</FieldLabel>
                        <FieldPrimitive.Control
                            render={<select className={inputBox} ref={select} />}
                            defaultValue={draftText(data, 'resort_id') ?? resort?.id ?? ''}
                        >
                            <option value="">No Resort</option>
                            {resorts.map(choice => (
                                <option key={choice.id} value={choice.id}>
                                    {choice.name}
                                </option>
                            ))}
                        </FieldPrimitive.Control>
                        <FieldError />
                    </Field>
                </ParkForm>
            )}
        </>
    );
}
