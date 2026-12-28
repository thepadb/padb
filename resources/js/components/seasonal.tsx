import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { CalendarDaysIcon } from 'lucide-react';
import { dataTable, Section } from '@/components/sheet';
import { textLink, touchTarget } from '@/components/text';
import type { SeasonalOccurrenceResource } from '@/generated/types';
import { eventUrl, occurrenceDates } from '@/lib/event';

/** Says in words as well as colour that a record is Seasonal. */
export function SeasonalMarker({ seasonal }: { seasonal: boolean }) {
    if (!seasonal) return null;
    return (
        <p className="mt-2 inline-flex items-center gap-1.5 rounded-md border bg-secondary px-2 py-0.5 text-sm text-secondary-foreground">
            <CalendarDaysIcon aria-hidden="true" className="size-4" />
            Seasonal
        </p>
    );
}

/** The Occurrences a record ran in, when it has any. */
export function SeasonalOccurrences({
    occurrences,
    className,
}: {
    occurrences: ReadonlyArray<SeasonalOccurrenceResource>;
    className?: string;
}) {
    if (occurrences.length === 0) return null;
    return (
        <Section title="Occurrences" count={occurrences.length} className={className}>
            <table className={dataTable}>
                <thead>
                    <tr>
                        <th>Event</th>
                        <th>Dates</th>
                    </tr>
                </thead>
                <tbody>
                    {occurrences.map(occurrence => (
                        <tr key={occurrence.id}>
                            <td>
                                <Link href={eventUrl(occurrence.event)} className={cn(textLink, touchTarget)}>
                                    {occurrence.event.name}
                                </Link>
                            </td>
                            <td>{occurrenceDates(occurrence)}</td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </Section>
    );
}
