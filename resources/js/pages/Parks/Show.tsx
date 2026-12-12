import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import {
    Breadcrumbs,
    EmptyNote,
    Facts,
    HistoryTable,
    Placeholder,
    RecordName,
    Section,
    StatusName,
} from '@/components/sheet';
import { compactText, textLink, touchTarget } from '@/components/text';
import { index as parksIndex } from '@/generated/routes/parks';
import type { ParkShowProps } from '@/generated/types';
import { countryName } from '@/lib/country';
import { statusLine } from '@/lib/status';

// Every block but the placeholder sits in the first column; from xl the placeholder moves beside them.
const firstColumn = 'xl:col-start-1';

export default function ParkShow({ park }: ParkShowProps) {
    return (
        <div className="grid xl:grid-cols-[minmax(0,1fr)_15rem] xl:gap-x-10">
            <Breadcrumbs className={firstColumn}>
                {[
                    <Link key="parks" href={parksIndex.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    park.name,
                ]}
            </Breadcrumbs>
            <Placeholder
                name={park.name}
                className="mt-4 aspect-[3/1] w-full rounded-md xl:col-start-2 xl:row-span-5 xl:row-start-1 xl:mt-0 xl:aspect-square"
            />
            <RecordName
                name={park.name}
                line={statusLine(park.status_history)}
                className={cn(firstColumn, 'mt-4 mb-8')}
            />
            <Section title="Details" className={firstColumn}>
                <Facts facts={[{ label: 'Country', value: countryName(park.country) }]} />
            </Section>
            <Section title="Areas" count={park.areas.length} className={firstColumn}>
                {park.areas.length === 0 ? (
                    <EmptyNote>No Areas yet.</EmptyNote>
                ) : (
                    <ul className="flex flex-wrap gap-1.5">
                        {park.areas.map(area => (
                            <li key={area.id} className={cn(compactText, 'rounded-md border bg-muted px-2 py-0.5')}>
                                {area.name}
                            </li>
                        ))}
                    </ul>
                )}
            </Section>
            <div className={cn(firstColumn, 'grid gap-x-8 md:grid-cols-2')}>
                <Section title="Status History">
                    <HistoryTable
                        headings={['Status', 'From']}
                        rows={park.status_history.map(entry => [
                            <StatusName key={entry.status} status={entry.status} />,
                            entry.began,
                        ])}
                        empty="No Status History yet."
                    />
                </Section>
                <Section title="Name History">
                    <HistoryTable
                        headings={['Name', 'First used']}
                        rows={park.name_history.map(entry => [entry.name, entry.first_used])}
                        empty="No Name History yet."
                    />
                </Section>
            </div>
        </div>
    );
}
