import { show as showResort } from '@/generated/routes/resorts';
import { parkParam } from '@/lib/park';

export function resortUrl(resort: { id: string; name: string }): string {
    return showResort.url({ resort: parkParam(resort) });
}
