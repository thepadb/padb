import type { Viewer } from '@/generated/types';

export function accountInitial({ username, email }: Pick<Viewer, 'username' | 'email'>): string {
    const [initial] = username ?? email;
    return (initial ?? '').toUpperCase();
}
