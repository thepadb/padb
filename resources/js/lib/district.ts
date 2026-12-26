import { show } from '@/generated/routes/districts';
import type { DistrictResource } from '@/generated/types';

export function districtUrl({ id, name }: Pick<DistrictResource, 'id' | 'name'>): string {
    const slug = name
        .replace(/[^a-z0-9]+/gi, '-')
        .replace(/^-|-$/g, '')
        .toLowerCase();
    return show.url({ district: slug ? `${id}-${slug}` : id });
}
