import { RevisionList } from '@/components/revision-list';
import type { RevisionPage } from '@/generated/types';

export function ParkRevisions({ id, page }: { id: string; page: RevisionPage }) {
    return <RevisionList page={page} endpoint={`/api/v1/parks/${id}/revisions`} leading="author" />;
}
