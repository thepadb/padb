import * as show from '@/generated/routes/shows';
import * as meet_and_greet from '@/generated/routes/meet_and_greets';
import * as walk_through from '@/generated/routes/walk_throughs';
import * as restaurant from '@/generated/routes/restaurants';
import * as shop from '@/generated/routes/shops';
import { revisions as showRevisions } from '@/generated/routes/api/shows';
import { revisions as meet_and_greetRevisions } from '@/generated/routes/api/meet_and_greets';
import { revisions as walk_throughRevisions } from '@/generated/routes/api/walk_throughs';
import { revisions as restaurantRevisions } from '@/generated/routes/api/restaurants';
import { revisions as shopRevisions } from '@/generated/routes/api/shops';

export type SimplePlacedActions = {
    label: string;
    changeDetails: string;
    changeName: string;
    changeNameHistory: string;
    changeStatus: string;
    changeStatusHistory: string;
    revisions: (after: string | undefined) => string;
};

export const showUrl = ({ id }: { id: string }) => `/shows/${id}`;

export function showActions(id: string): SimplePlacedActions {
    const params = { show: id };
    return {
        label: 'Show',
        changeDetails: show.change_details.url(params),
        changeName: show.change_name.url(params),
        changeNameHistory: show.change_name_history.url(params),
        changeStatus: show.change_status.url(params),
        changeStatusHistory: show.change_status_history.url(params),
        revisions: after => showRevisions.url(params, { query: { after } }),
    };
}

export const meet_and_greetUrl = ({ id }: { id: string }) => `/meet-and-greets/${id}`;

export function meet_and_greetActions(id: string): SimplePlacedActions {
    const params = { meet_and_greet: id };
    return {
        label: 'Meet & Greet',
        changeDetails: meet_and_greet.change_details.url(params),
        changeName: meet_and_greet.change_name.url(params),
        changeNameHistory: meet_and_greet.change_name_history.url(params),
        changeStatus: meet_and_greet.change_status.url(params),
        changeStatusHistory: meet_and_greet.change_status_history.url(params),
        revisions: after => meet_and_greetRevisions.url(params, { query: { after } }),
    };
}

export const walk_throughUrl = ({ id }: { id: string }) => `/walk-throughs/${id}`;

export function walk_throughActions(id: string): SimplePlacedActions {
    const params = { walk_through: id };
    return {
        label: 'Walk-through',
        changeDetails: walk_through.change_details.url(params),
        changeName: walk_through.change_name.url(params),
        changeNameHistory: walk_through.change_name_history.url(params),
        changeStatus: walk_through.change_status.url(params),
        changeStatusHistory: walk_through.change_status_history.url(params),
        revisions: after => walk_throughRevisions.url(params, { query: { after } }),
    };
}

export const restaurantUrl = ({ id }: { id: string }) => `/restaurants/${id}`;

export function restaurantActions(id: string): SimplePlacedActions {
    const params = { restaurant: id };
    return {
        label: 'Restaurant',
        changeDetails: restaurant.change_details.url(params),
        changeName: restaurant.change_name.url(params),
        changeNameHistory: restaurant.change_name_history.url(params),
        changeStatus: restaurant.change_status.url(params),
        changeStatusHistory: restaurant.change_status_history.url(params),
        revisions: after => restaurantRevisions.url(params, { query: { after } }),
    };
}

export const shopUrl = ({ id }: { id: string }) => `/shops/${id}`;

export function shopActions(id: string): SimplePlacedActions {
    const params = { shop: id };
    return {
        label: 'Shop',
        changeDetails: shop.change_details.url(params),
        changeName: shop.change_name.url(params),
        changeNameHistory: shop.change_name_history.url(params),
        changeStatus: shop.change_status.url(params),
        changeStatusHistory: shop.change_status_history.url(params),
        revisions: after => shopRevisions.url(params, { query: { after } }),
    };
}
