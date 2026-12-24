import { Field as FieldPrimitive } from '@base-ui/react/field';
import { EmptyNote } from '@/components/sheet';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input, inputBox } from '@/components/ui/input';
import type { CoasterStatsResource } from '@/generated/types';
import { type CoasterDraft, coasterFields, coasterKeys, coasterUnit, formatCoasterValue } from '@/lib/ride';

export function CoasterStatsFields({
    value,
    onChange,
}: {
    value: CoasterDraft;
    onChange: (value: CoasterDraft) => void;
}) {
    return (
        <fieldset className="space-y-3">
            <legend className="font-medium">Coaster stats</legend>
            <Field name="coaster">
                <FieldError />
            </Field>
            <div className="grid gap-4 sm:grid-cols-2">
                {coasterKeys.map(field => {
                    const unit = coasterUnit(field);
                    return (
                        <Field key={field} name={field}>
                            <FieldLabel>{unit ? `${coasterFields[field]} (${unit})` : coasterFields[field]}</FieldLabel>
                            {field === 'launched' ? (
                                <FieldPrimitive.Control
                                    render={<select className={inputBox} />}
                                    value={value[field]}
                                    onChange={event => onChange({ ...value, [field]: event.target.value })}
                                >
                                    <option value="">Not recorded</option>
                                    <option value="true">Yes</option>
                                    <option value="false">No</option>
                                </FieldPrimitive.Control>
                            ) : (
                                <Input
                                    type="number"
                                    inputMode={field === 'inversions' ? 'numeric' : 'decimal'}
                                    min={field === 'inversions' ? 0 : undefined}
                                    step={field === 'inversions' ? 1 : 'any'}
                                    value={value[field]}
                                    onChange={event => onChange({ ...value, [field]: event.target.value })}
                                />
                            )}
                            <FieldError />
                        </Field>
                    );
                })}
            </div>
        </fieldset>
    );
}

export function coasterFacts(stats: CoasterStatsResource | null | undefined) {
    return coasterKeys.map(field => ({
        label: coasterFields[field],
        value: formatCoasterValue(field, stats?.[field] ?? null) ?? <EmptyNote>None recorded</EmptyNote>,
    }));
}
