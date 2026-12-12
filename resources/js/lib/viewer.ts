import type { Viewer } from '@/generated/types';

/** Whether the viewer may edit: signed in and onboarded, so they have a username. */
export function canEdit(viewer: Viewer | null | undefined): boolean {
    return !!viewer?.username;
}
