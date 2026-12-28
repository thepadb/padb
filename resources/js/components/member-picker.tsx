import { useId } from 'react';
import { quietNote } from '@/components/text';
import { Checkbox } from '@/components/ui/checkbox';
import type { OccurrenceMemberResource, ParkMemberResource } from '@/generated/types';
import { memberKindNames } from '@/lib/event';

export type MemberDraft = Pick<OccurrenceMemberResource, 'kind' | 'id'>;

/** Ticks what ran in an Occurrence, from its Park's records, grouped by kind. */
export function MemberPicker({
    value,
    options,
    onValueChange,
}: {
    value: ReadonlyArray<MemberDraft>;
    options: ReadonlyArray<ParkMemberResource>;
    onValueChange: (members: Array<MemberDraft>) => void;
}) {
    const id = useId();
    const chosen = new Set(value.map(member => member.id));
    return (
        <fieldset className="grid gap-2">
            <legend className="mb-1 text-sm font-medium">Members</legend>
            {options.length === 0 && <p className={quietNote}>This Park has nothing to list yet.</p>}
            {Object.entries(memberKindNames).map(([kind, heading]) => {
                const records = options.filter(option => option.kind === kind);
                if (records.length === 0) return null;
                return (
                    <fieldset key={kind}>
                        <legend className="text-sm text-muted-foreground">{heading}</legend>
                        <div className="flex flex-wrap gap-x-5">
                            {records.map(record => (
                                // biome-ignore lint/a11y/noLabelWithoutControl: the Checkbox is its control
                                <label key={record.id} className="flex min-h-11 items-center gap-3 text-sm lg:min-h-8">
                                    <Checkbox
                                        aria-labelledby={`${id}-${record.id}`}
                                        checked={chosen.has(record.id)}
                                        onCheckedChange={checked =>
                                            onValueChange(
                                                checked
                                                    ? [...value, { kind: record.kind, id: record.id }]
                                                    : value.filter(member => member.id !== record.id),
                                            )
                                        }
                                    />
                                    <span id={`${id}-${record.id}`} className="break-words">
                                        {record.name}
                                        {record.area !== null && (
                                            <span className="text-muted-foreground"> ({record.area})</span>
                                        )}
                                    </span>
                                </label>
                            ))}
                        </div>
                    </fieldset>
                );
            })}
        </fieldset>
    );
}
