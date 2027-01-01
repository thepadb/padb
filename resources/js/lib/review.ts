import type {
    Category,
    DistrictResource,
    EventResource,
    HotelResource,
    ManufacturerResource,
    NameHistoryEntryResource,
    OccurrenceResource,
    OperatorResource,
    OwnerResource,
    ParkResource,
    RecordType,
    ResortResource,
    RideModelResource,
    RideResource,
    RestaurantResource,
    Season,
    ShopResource,
    ShowResource,
    StatusHistoryEntryResource,
} from '@/generated/types';
import { show as showHotel } from '@/generated/routes/hotels';
import { show as showResort } from '@/generated/routes/resorts';
import { countryName } from './country';
import { districtUrl } from './district';
import { eventUrl, occurrenceDates, seasonNames } from './event';
import { manufacturerUrl } from './manufacturer';
import { operatorUrl } from './operator';
import { ownerLabels } from './owner';
import { parkUrl } from './park';
import { partialDateName } from './partial-date';
import { categoryName, coasterFields, coasterKeys, formatCoasterValue, formatHeightCm, rideUrl } from './ride';
import { rideModelUrl } from './ride-model';
import { meet_and_greetUrl, restaurantUrl, shopUrl, showUrl, walk_throughUrl } from './simple-placed';
import { statusName } from './status';

/** The longest reason a Rejection may give; the server refuses longer (`MAX_REASON_LENGTH` in `src/models/review.rs`). */
export const MAX_REASON_LENGTH = 500;

type Change<T> = { from: T | null; to: T | null };
type History<T> = {
    added?: Array<T & { position: number }>;
    removed?: Array<T & { position: number }>;
    changed?: Array<{ position: number; from: T; to: T }>;
};
type ManufacturerPayload = {
    name?: Change<string>;
    country?: Change<string>;
    name_history?: History<NameHistoryEntryResource>;
};
type OperatorEntry = { operator: { id: string; name: string }; took_over: string | null };
type RecordHistoryPayload = ManufacturerPayload & {
    status_history?: History<StatusHistoryEntryResource>;
};
type ResortPayload = RecordHistoryPayload & {
    operator_history?: History<OperatorEntry>;
};
type ResortChildPayload = Omit<RecordHistoryPayload, 'country'> & {
    resort_id?: Change<string>;
};
type ParkPayload = ResortPayload & {
    resort?: Change<string>;
    areas?: {
        added?: Array<{ id: string; name: string }>;
        removed?: Array<{ id: string; name: string }>;
        changed?: Array<{ id: string; name: Change<string> }>;
    };
};

type RidePayload = Partial<Record<keyof typeof coasterFields, Change<number | boolean>>> & {
    name?: Change<string>;
    park?: Change<{ id: string; name: string }>;
    owner?: Change<OwnerResource>;
    category?: Change<Category>;
    area?: Change<{ id: string; name: string }>;
    manufacturer?: Change<{ id: string; name: string }>;
    ride_model?: Change<{ id: string; name: string }>;
    relocated_from?: Change<{ id: string; name: string }>;
    min_height_cm?: Change<number>;
    max_height_cm?: Change<number>;
    status_history?: History<StatusHistoryEntryResource>;
    name_history?: History<NameHistoryEntryResource>;
};

const manufacturerFieldNames = {
    name: 'Name',
    country: 'Country',
    name_history: 'Name History',
};
const resortFieldNames = {
    ...manufacturerFieldNames,
    status_history: 'Status History',
    operator_history: 'Operator History',
};
const resortChildFieldNames = {
    name: 'Name',
    name_history: 'Name History',
    status_history: 'Status History',
    resort_id: 'Resort',
};
const parkFieldNames = {
    ...resortFieldNames,
    resort: 'Resort',
    areas: 'Areas',
};
const rideFieldNames = {
    name: 'Name',
    park: 'Park',
    category: 'Category',
    area: 'Area',
    manufacturer: 'Manufacturer',
    ride_model: 'Ride Model',
    relocated_from: 'Relocated from',
    min_height_cm: 'Minimum height',
    max_height_cm: 'Maximum height',
    ...coasterFields,
    status_history: 'Status History',
    name_history: 'Name History',
};
const businessFieldNames = { ...rideFieldNames, owner: 'Owner' };

type Row = {
    key: string;
    label?: string;
    before: string | null;
    proposed: string | null;
    /** The entry's own current value, where entries are judged one by one */
    current?: string | null;
};
type Field = { key: string; rows: Array<Row>; current: string | null };

function historyRows<T>(history: History<T>, format: (entry: T) => string): Array<Row> {
    return [
        ...(history.removed ?? []).map(entry => ({
            key: `removed-${entry.position}`,
            label: `Removed entry ${entry.position + 1}`,
            before: format(entry),
            proposed: null,
        })),
        ...(history.changed ?? []).map(entry => ({
            key: `changed-${entry.position}`,
            label: `Changed entry ${entry.position + 1}`,
            before: format(entry.from),
            proposed: format(entry.to),
        })),
        ...(history.added ?? []).map(entry => ({
            key: `added-${entry.position}`,
            label: `Added entry ${entry.position + 1}`,
            before: null,
            proposed: format(entry),
        })),
    ];
}

function nameEntry({ name, first_used }: NameHistoryEntryResource): string {
    return first_used ? `${name}, first used ${partialDateName(first_used)}` : name;
}

function statusEntry({ status, began }: StatusHistoryEntryResource): string {
    return `${statusName(status)}, ${began ? partialDateName(began) : 'date unknown'}`;
}

// Revisions saved before members have none
function occurrenceEntry({ start, end, members = [] }: OccurrenceResource): string {
    const dates = occurrenceDates({ start, end });
    return members.length === 0 ? dates : `${dates}: ${members.map(member => member.name).join(', ')}`;
}

function operatorEntry({ operator, took_over }: OperatorEntry): string {
    return `${operator.name}, ${took_over ? partialDateName(took_over) : 'date unknown'}`;
}

function basicFields(
    changes: ManufacturerPayload,
    record: { name: string; country?: string | null } | null,
): Array<Field> {
    const fields: Array<Field> = [];
    const country = (code: string | null) => (code ? countryName(code) : null);
    if (changes.name)
        fields.push({
            key: 'name',
            rows: [{ key: 'name', before: changes.name.from, proposed: changes.name.to }],
            current: record?.name ?? null,
        });
    if (changes.country)
        fields.push({
            key: 'country',
            rows: [{ key: 'country', before: country(changes.country.from), proposed: country(changes.country.to) }],
            current: country(record?.country ?? null),
        });
    return fields;
}

function nameHistoryField(
    changes: History<NameHistoryEntryResource>,
    current?: Array<NameHistoryEntryResource>,
): Field {
    return {
        key: 'name_history',
        rows: historyRows(changes, nameEntry),
        current: current?.map(nameEntry).join('; ') ?? null,
    };
}

/** The fields of a Manufacturer's or an Operator's Revision, which record the same facts. */
function companyFields(payload: unknown, manufacturer: ManufacturerResource | OperatorResource | null): Array<Field> {
    const changes = payload as ManufacturerPayload;
    const fields = basicFields(changes, manufacturer);
    if (changes.name_history) fields.push(nameHistoryField(changes.name_history, manufacturer?.name_history));
    return fields;
}

function resortFields(
    changes: RecordHistoryPayload,
    record: (Omit<ResortResource, 'country' | 'operator_history'> & { country?: string }) | null,
): Array<Field> {
    const fields = basicFields(changes, record);
    if (changes.status_history)
        fields.push({
            key: 'status_history',
            rows: historyRows(changes.status_history, statusEntry),
            current: record?.status_history.map(statusEntry).join('; ') ?? null,
        });
    if (changes.name_history) fields.push(nameHistoryField(changes.name_history, record?.name_history));
    return fields;
}

function operatorHistoryField(changes: History<OperatorEntry>, current?: ReadonlyArray<OperatorEntry>): Field {
    return {
        key: 'operator_history',
        rows: historyRows(changes, operatorEntry),
        current: current?.map(operatorEntry).join('; ') ?? null,
    };
}

function resortReviewFields(payload: unknown, resort: ResortResource | null): Array<Field> {
    const changes = payload as ResortPayload;
    const fields = resortFields(changes, resort);
    if (changes.operator_history) fields.push(operatorHistoryField(changes.operator_history, resort?.operator_history));
    return fields;
}

function resortChildFields(changes: ResortChildPayload, record: HotelResource | DistrictResource | null): Array<Field> {
    const fields = resortFields(changes, record);
    if (changes.resort_id)
        fields.push({
            key: 'resort_id',
            rows: [{ key: 'resort_id', before: changes.resort_id.from, proposed: changes.resort_id.to }],
            current: record?.resort_id ?? null,
        });
    return fields;
}

function parkFields(payload: unknown, park: ParkResource | null): Array<Field> {
    const changes = payload as ParkPayload;
    const fields = resortFields(changes, park);
    if (changes.resort) {
        const { from, to } = changes.resort;
        const display = (id: string | null) => (id && park?.resort?.id === id ? park.resort.name : id);
        fields.push({
            key: 'resort',
            rows: [{ key: 'resort', before: display(from), proposed: display(to) }],
            current: park?.resort?.name ?? null,
        });
    }
    if (changes.operator_history) fields.push(operatorHistoryField(changes.operator_history, park?.operator_history));
    if (changes.areas) {
        const { added = [], removed = [], changed = [] } = changes.areas;
        const rows = [
            ...removed.map(area => ({ key: area.id, label: 'Removed', before: area.name, proposed: null })),
            ...changed.map(area => ({
                key: area.id,
                label: 'Changed',
                before: area.name.from,
                proposed: area.name.to,
            })),
            ...added.map(area => ({ key: area.id, label: 'Added', before: null, proposed: area.name })),
        ];
        fields.push({
            key: 'areas',
            rows: rows.map(row => ({
                ...row,
                current: park?.areas.find(area => area.id === row.key)?.name ?? null,
            })),
            current: park?.areas.map(area => area.name).join('; ') ?? null,
        });
    }
    return fields;
}

function rideFields(
    payload: unknown,
    ride: RideResource | RideModelResource | ShowResource | RestaurantResource | ShopResource | EventResource | null,
): Array<Field> {
    const changes = payload as RidePayload;
    const fields: Array<Field> = [];
    if (changes.name)
        fields.push({
            key: 'name',
            rows: [{ key: 'name', before: changes.name.from, proposed: changes.name.to }],
            current: ride?.name ?? null,
        });
    if (changes.park)
        fields.push({
            key: 'park',
            rows: [
                {
                    key: 'park',
                    before: changes.park.from?.name ?? null,
                    proposed: changes.park.to?.name ?? null,
                },
            ],
            current: ride && 'park' in ride ? (ride.park?.name ?? null) : null,
        });
    if (changes.owner) {
        const name = (owner: OwnerResource | null) => (owner ? `${owner.name} (${ownerLabels[owner.type]})` : null);
        fields.push({
            key: 'owner',
            rows: [{ key: 'owner', before: name(changes.owner.from), proposed: name(changes.owner.to) }],
            current: ride && 'owner' in ride ? name(ride.owner) : null,
        });
    }
    if (changes.category)
        fields.push({
            key: 'category',
            rows: [
                {
                    key: 'category',
                    before: changes.category.from ? categoryName(changes.category.from) : null,
                    proposed: changes.category.to ? categoryName(changes.category.to) : null,
                },
            ],
            current: ride && 'category' in ride && ride.category ? categoryName(ride.category) : null,
        });
    if (changes.area)
        fields.push({
            key: 'area',
            rows: [
                {
                    key: 'area',
                    before: changes.area.from?.name ?? null,
                    proposed: changes.area.to?.name ?? null,
                },
            ],
            current: ride && 'area' in ride ? (ride.area?.name ?? null) : null,
        });
    if (changes.manufacturer)
        fields.push({
            key: 'manufacturer',
            rows: [
                {
                    key: 'manufacturer',
                    before: changes.manufacturer.from?.name ?? null,
                    proposed: changes.manufacturer.to?.name ?? null,
                },
            ],
            current: ride && 'manufacturer' in ride ? (ride.manufacturer?.name ?? null) : null,
        });
    if (changes.ride_model)
        fields.push({
            key: 'ride_model',
            rows: [
                {
                    key: 'ride_model',
                    before: changes.ride_model.from?.name ?? null,
                    proposed: changes.ride_model.to?.name ?? null,
                },
            ],
            current: ride && 'ride_model' in ride ? (ride.ride_model?.name ?? null) : null,
        });
    if (changes.relocated_from)
        fields.push({
            key: 'relocated_from',
            rows: [
                {
                    key: 'relocated_from',
                    before: changes.relocated_from.from?.name ?? null,
                    proposed: changes.relocated_from.to?.name ?? null,
                },
            ],
            current: ride && 'relocated_from' in ride ? (ride.relocated_from?.name ?? null) : null,
        });
    if (changes.min_height_cm)
        fields.push({
            key: 'min_height_cm',
            rows: [
                {
                    key: 'min_height_cm',
                    before: formatHeightCm(changes.min_height_cm.from),
                    proposed: formatHeightCm(changes.min_height_cm.to),
                },
            ],
            current: ride && 'min_height_cm' in ride ? formatHeightCm(ride.min_height_cm) : null,
        });
    if (changes.max_height_cm)
        fields.push({
            key: 'max_height_cm',
            rows: [
                {
                    key: 'max_height_cm',
                    before: formatHeightCm(changes.max_height_cm.from),
                    proposed: formatHeightCm(changes.max_height_cm.to),
                },
            ],
            current: ride && 'max_height_cm' in ride ? formatHeightCm(ride.max_height_cm) : null,
        });
    for (const key of coasterKeys) {
        const change = changes[key];
        if (change) {
            fields.push({
                key,
                rows: [
                    { key, before: formatCoasterValue(key, change.from), proposed: formatCoasterValue(key, change.to) },
                ],
                current: formatCoasterValue(key, ride && 'coaster' in ride ? (ride.coaster?.[key] ?? null) : null),
            });
        }
    }
    if (changes.status_history)
        fields.push({
            key: 'status_history',
            rows: historyRows(changes.status_history, statusEntry),
            current: ride && 'status_history' in ride ? ride.status_history.map(statusEntry).join('; ') : null,
        });
    if (changes.name_history) fields.push(nameHistoryField(changes.name_history, ride?.name_history));
    return fields;
}

function eventFields(payload: unknown, event: EventResource | null): Array<Field> {
    const fields = rideFields(payload, event);
    const { season, occurrences } = payload as { season?: Change<Season>; occurrences?: History<OccurrenceResource> };
    if (season) {
        fields.push({
            key: 'season',
            rows: [
                {
                    key: 'season',
                    before: season.from ? seasonNames[season.from] : null,
                    proposed: season.to ? seasonNames[season.to] : null,
                },
            ],
            current: event ? seasonNames[event.season] : null,
        });
    }
    if (occurrences) {
        fields.push({
            key: 'occurrences',
            rows: historyRows(occurrences, occurrenceEntry),
            current: event?.occurrences.map(occurrenceEntry).join('; ') ?? null,
        });
    }
    return fields;
}

type RecordReview = {
    label: string;
    fieldNames: Record<string, string>;
    fields: (payload: unknown, current: unknown) => Array<Field>;
    url: (current: unknown) => string | null;
    recordUrl: (record: { id: string; name: string | null }) => string;
};

// See ADR 0012.
export const recordReviews: Record<RecordType, RecordReview> = {
    manufacturer: {
        label: 'Manufacturer',
        fieldNames: manufacturerFieldNames,
        fields: (payload, current) => companyFields(payload, current as ManufacturerResource | null),
        url: current => (current ? manufacturerUrl(current as ManufacturerResource) : null),
        recordUrl: manufacturerUrl,
    },
    operator: {
        label: 'Operator',
        fieldNames: manufacturerFieldNames,
        fields: (payload, current) => companyFields(payload, current as OperatorResource | null),
        url: current => (current ? operatorUrl(current as OperatorResource) : null),
        recordUrl: operatorUrl,
    },
    park: {
        label: 'Park',
        fieldNames: parkFieldNames,
        fields: (payload, current) => parkFields(payload, current as ParkResource | null),
        url: current => (current ? parkUrl(current as ParkResource) : null),
        recordUrl: ({ id, name }) => parkUrl({ id, name: name ?? '' }),
    },
    resort: {
        label: 'Resort',
        fieldNames: resortFieldNames,
        fields: (payload, current) => resortReviewFields(payload, current as ResortResource | null),
        url: current => (current ? showResort.url({ resort: (current as ResortResource).id }) : null),
        recordUrl: ({ id }) => showResort.url({ resort: id }),
    },
    hotel: {
        label: 'Hotel',
        fieldNames: resortChildFieldNames,
        fields: (payload, current) => resortChildFields(payload as ResortChildPayload, current as HotelResource | null),
        url: current => (current ? showHotel.url({ hotel: (current as HotelResource).id }) : null),
        recordUrl: ({ id }) => showHotel.url({ hotel: id }),
    },
    district: {
        label: 'District',
        fieldNames: resortChildFieldNames,
        fields: (payload, current) =>
            resortChildFields(payload as ResortChildPayload, current as DistrictResource | null),
        url: current => (current ? districtUrl(current as DistrictResource) : null),
        recordUrl: ({ id, name }) => districtUrl({ id, name: name ?? '' }),
    },
    ride: {
        label: 'Ride',
        fieldNames: rideFieldNames,
        fields: (payload, current) => rideFields(payload, current as RideResource | null),
        url: current => (current ? rideUrl(current as RideResource) : null),
        recordUrl: ({ id }) => rideUrl({ id }),
    },
    ride_model: {
        label: 'Ride Model',
        fieldNames: rideFieldNames,
        fields: (payload, current) => rideFields(payload, current as RideModelResource | null),
        url: current => (current ? rideModelUrl(current as RideModelResource) : null),
        recordUrl: rideModelUrl,
    },
    show: {
        label: 'Show',
        fieldNames: rideFieldNames,
        fields: (payload, current) => rideFields(payload, current as ShowResource | null),
        url: current => (current ? showUrl(current as ShowResource) : null),
        recordUrl: ({ id }) => showUrl({ id }),
    },
    meet_and_greet: {
        label: 'Meet & Greet',
        fieldNames: rideFieldNames,
        fields: (payload, current) => rideFields(payload, current as ShowResource | null),
        url: current => (current ? meet_and_greetUrl(current as ShowResource) : null),
        recordUrl: ({ id }) => meet_and_greetUrl({ id }),
    },
    walk_through: {
        label: 'Walk-through',
        fieldNames: rideFieldNames,
        fields: (payload, current) => rideFields(payload, current as ShowResource | null),
        url: current => (current ? walk_throughUrl(current as ShowResource) : null),
        recordUrl: ({ id }) => walk_throughUrl({ id }),
    },
    restaurant: {
        label: 'Restaurant',
        fieldNames: businessFieldNames,
        fields: (payload, current) => rideFields(payload, current as RestaurantResource | null),
        url: current => (current ? restaurantUrl(current as RestaurantResource) : null),
        recordUrl: ({ id }) => restaurantUrl({ id }),
    },
    shop: {
        label: 'Shop',
        fieldNames: businessFieldNames,
        fields: (payload, current) => rideFields(payload, current as ShopResource | null),
        url: current => (current ? shopUrl(current as ShopResource) : null),
        recordUrl: ({ id }) => shopUrl({ id }),
    },
    event: {
        label: 'Event',
        fieldNames: {
            name: 'Name',
            park: 'Park',
            season: 'Season',
            name_history: 'Name History',
            occurrences: 'Occurrences',
        },
        fields: (payload, current) => eventFields(payload, current as EventResource | null),
        url: current => (current ? eventUrl(current as EventResource) : null),
        recordUrl: eventUrl,
    },
};

/** Names a Revision's skipped fields in words. Areas are skipped one by one, as `areas.<id>`. See ADR 0012. */
export function skippedFieldNames(type: RecordType, fields: ReadonlyArray<string>): string {
    const areas = fields.filter(field => field.startsWith('areas.')).length;
    const names = fields
        .filter(field => !field.startsWith('areas.'))
        .map(field => recordReviews[type].fieldNames[field] ?? field);
    if (areas > 0) names.push(areas === 1 ? '1 Area' : `${areas} Areas`);
    return names.join(', ');
}

type Recent = { id: string; accepted_at: string | null };

/** Recent Revisions with those Rejected from this page put back, most recently Accepted first, as the server orders them. */
export function withRejected<T extends Recent>(revisions: Array<T>, rejected: Array<T>): Array<T> {
    const shown = new Set(revisions.map(revision => revision.id));
    const later = (a: T, b: T) => (b.accepted_at ?? '').localeCompare(a.accepted_at ?? '') || b.id.localeCompare(a.id);
    return [...revisions, ...rejected.filter(revision => !shown.has(revision.id))].sort(later);
}
