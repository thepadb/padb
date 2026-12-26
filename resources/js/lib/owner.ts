import type { OwnerResource } from '@/generated/types';
import { parkUrl } from '@/lib/park';

export const ownerLabels = { park: 'Park', hotel: 'Hotel', district: 'District' } as const;

export function ownerValue(owner: OwnerResource) {
    return `${owner.type}:${owner.id}`;
}

export function ownerUrl(owner: OwnerResource) {
    return owner.type === 'park' ? parkUrl(owner) : `/${owner.type}s/${owner.id}`;
}
