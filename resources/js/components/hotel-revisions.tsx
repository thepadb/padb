import { RevisionList } from '@/components/revision-list';
import { hotel_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function HotelRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ hotel: id }, { query: { after } })}
            leading="author"
        />
    );
}
