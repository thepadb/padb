import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { EmptyNote, Section, StatusName } from '@/components/sheet';
import { quietNote, textLink, touchTarget } from '@/components/text';
import type { OwnedBusinesses as Businesses, RestaurantSummaryResource } from '@/generated/types';
import { restaurantUrl, shopUrl } from '@/lib/simple-placed';

export function OwnedBusinesses({
    businesses,
    newRestaurant,
    newShop,
    className,
}: {
    businesses: Businesses;
    newRestaurant?: string;
    newShop?: string;
    className: string;
}) {
    return (
        <>
            <BusinessList
                title="Restaurants"
                singular="Restaurant"
                rows={businesses.restaurants}
                url={restaurantUrl}
                addUrl={newRestaurant}
                className={className}
            />
            <BusinessList
                title="Shops"
                singular="Shop"
                rows={businesses.shops}
                url={shopUrl}
                addUrl={newShop}
                className={className}
            />
        </>
    );
}

function BusinessList({
    title,
    singular,
    rows,
    url,
    addUrl,
    className,
}: {
    title: string;
    singular: string;
    rows: Array<RestaurantSummaryResource>;
    url: (record: RestaurantSummaryResource) => string;
    addUrl?: string;
    className: string;
}) {
    return (
        <Section
            title={title}
            count={rows.length}
            className={className}
            action={
                addUrl && (
                    <Link href={addUrl} className={cn(textLink, touchTarget)}>
                        Add {singular}
                    </Link>
                )
            }
        >
            {rows.length ? (
                <ul className="divide-y divide-border border-y border-border">
                    {rows.map(record => (
                        <li
                            key={record.id}
                            className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2"
                        >
                            <Link href={url(record)} className={cn(textLink, touchTarget)}>
                                {record.name}
                            </Link>
                            {record.status && (
                                <span className={cn('flex items-center gap-2', quietNote)}>
                                    <StatusName status={record.status} />
                                </span>
                            )}
                        </li>
                    ))}
                </ul>
            ) : (
                <EmptyNote>{`No ${title} yet.`}</EmptyNote>
            )}
        </Section>
    );
}
