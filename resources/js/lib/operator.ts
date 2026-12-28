import { index as listOperators } from '@/generated/routes/api/operators';
import { show } from '@/generated/routes/operators';
import type { OperatorsIndexProps } from '@/generated/types';

export function operatorUrl({ id }: { id: string }): string {
    return show.url({ operator: id });
}

export async function fetchOperatorsPage(after: string | undefined) {
    const response = await fetch(listOperators.url({ query: { after } }));
    if (!response.ok) return null;
    const page = (await response.json()) as OperatorsIndexProps;
    return { items: page.operators, next: page.next };
}
