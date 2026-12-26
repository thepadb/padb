import { Field as FieldPrimitive } from '@base-ui/react/field';
import { PencilIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { ParkForm } from '@/components/park-editors';
import { RevisionList } from '@/components/revision-list';
import { draftText, useTermsDraft, useTermsGate } from '@/components/terms-gate';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { inputBox } from '@/components/ui/input';
import { event_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage, Season } from '@/generated/types';
import { seasonNames } from '@/lib/event';
import { useHydrated } from '@/lib/use-hydrated';

export function SeasonField({
    initial,
    label = 'Season',
    focus,
}: {
    initial?: string;
    label?: string;
    focus?: boolean;
}) {
    const select = useRef<HTMLSelectElement>(null);
    useEffect(() => {
        if (focus) select.current?.focus();
    }, [focus]);
    return (
        <Field name="season">
            <FieldLabel>{label}</FieldLabel>
            <FieldPrimitive.Control render={<select className={inputBox} ref={select} />} defaultValue={initial ?? ''}>
                <option value="">Choose a Season</option>
                {Object.entries(seasonNames).map(([season, name]) => (
                    <option key={season} value={season}>
                        {name}
                    </option>
                ))}
            </FieldPrimitive.Control>
            <FieldError />
        </Field>
    );
}

export function SeasonEditor({
    action,
    season,
    version,
    canEdit,
}: {
    action: string;
    season: Season;
    version: string;
    canEdit: boolean;
}) {
    const hydrated = useHydrated();
    const { whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const [editing, setEditing] = useState(false);
    const [baseVersion, setBaseVersion] = useState(version);
    const button = useRef<HTMLButtonElement>(null);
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
                <span>{seasonNames[season]}</span>
                {canEdit && hydrated && (
                    <Button
                        ref={button}
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="size-11 lg:size-8"
                        aria-label="Edit Season"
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
                <ParkForm label="Change the Season" action={action} onSuccess={close} cancel={close}>
                    <input type="hidden" name="version" value={baseVersion} />
                    <SeasonField label="New Season" initial={draftText(data, 'season') ?? season} focus />
                </ParkForm>
            )}
        </>
    );
}

export function EventRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ event: id }, { query: { after } })}
            leading="author"
        />
    );
}
