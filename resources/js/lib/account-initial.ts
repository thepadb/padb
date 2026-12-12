import type { Viewer } from '@/generated/types';

export function accountInitial({ username, email }: Viewer): string {
    const [initial] = username ?? email;
    return (initial ?? '').toUpperCase();
}
