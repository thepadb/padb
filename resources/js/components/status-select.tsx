// Choosing a Status from the list. See docs/agents/design.md, "Forms"
import type { ParkStatus } from '@/generated/types';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { statusItems } from '@/lib/status';

/**
 * A Status chosen from the list, or the placeholder until one is: controlled with `value` and `onValueChange`, or
 * holding its own and submitted with its form as `name`.
 */
export function StatusSelect({
    value,
    onValueChange,
    name,
    autoFocus,
}: {
    value?: ParkStatus | null;
    onValueChange?: (value: ParkStatus | null) => void;
    name?: string;
    autoFocus?: boolean;
}) {
    return (
        <Select items={statusItems} value={value} onValueChange={onValueChange} name={name}>
            <SelectTrigger autoFocus={autoFocus}>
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
    );
}
