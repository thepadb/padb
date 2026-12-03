// The dimmed page and the centred panel every dialog shares. See docs/agents/design.md

/** The dimmed page behind a dialog. */
export const dialogBackdrop = 'fixed inset-0 z-50 bg-overlay';

/** A dialog's panel, centred and kept within the screen; add its width and layout. */
export const dialogPopup =
    'fixed top-1/2 left-1/2 z-50 max-h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 rounded-lg border bg-card text-card-foreground shadow-xl';
