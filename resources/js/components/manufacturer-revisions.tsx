import { RevisionList } from '@/components/revision-list';
import { manufacturer_revisions as revisions } from '@/generated/routes/web_reads';
import type { RevisionPage } from '@/generated/types';

export function ManufacturerRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return (
        <RevisionList
            page={page}
            endpoint={after => revisions.url({ manufacturer: id }, { query: { after } })}
            leading="author"
        />
    );
}
