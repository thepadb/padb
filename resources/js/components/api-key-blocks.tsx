// API keys as a Moderator or Admin sees them, with Block, which asks first in an alert dialog, and Unblock, when they
// may. See ADR 0013 and docs/agents/design.md
import { AlertDialog } from '@base-ui/react/alert-dialog';
import { cn } from 'cn';
import { type ReactNode, useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import type { ModeratedApiKey } from '@/generated/types';
import { setApiKeyBlocked } from '@/lib/moderation';
import { dayOf } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';

export type ModeratedApiKeyItem = {
    username: string;
    canBlock: boolean;
    key: ModeratedApiKey;
    /** Said above the key's name, where the list spans Contributors */
    owner?: ReactNode;
};

export function ApiKeyBlocks({
    label,
    items,
    send = setApiKeyBlocked,
}: {
    label: string;
    items: Array<ModeratedApiKeyItem>;
    send?: typeof setApiKeyBlocked;
}) {
    const hydrated = useHydrated();
    const pressed = useRef<HTMLElement | null>(null);
    const [blocking, setBlocking] = useState<ModeratedApiKeyItem | null>(null);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState('');
    const [done, setDone] = useState('');
    const change = async ({ username, key }: ModeratedApiKeyItem, blocked: boolean) => {
        setBusy(true);
        setFailure('');
        setDone('');
        const failed = await send(username, key.id, blocked);
        setBusy(false);
        if (failed) return setFailure(failed);
        setBlocking(null);
        setDone(
            blocked ? `${key.name} is blocked. Requests with it are now refused.` : `${key.name} is no longer blocked.`,
        );
    };
    return (
        <div className="grid w-full max-w-xl gap-3">
            <ul aria-label={label} className="grid divide-y border-y">
                {items.map(item => {
                    const { key, canBlock, owner } = item;
                    return (
                        <li key={key.id} className="flex items-center justify-between gap-4 py-2">
                            <div className="min-w-0">
                                {owner}
                                <p className="break-words text-sm font-medium">{key.name}</p>
                                <p className={quietNote}>
                                    <code>{key.prefix}…</code>
                                    {key.blocked && <span className="font-medium text-foreground"> · Blocked</span>}
                                    {key.revoked && <span> · Revoked</span>}
                                </p>
                                <p className={quietNote}>
                                    Created {dayOf(key.created_at)} ·{' '}
                                    {key.last_used_at ? `Last used ${dayOf(key.last_used_at)}` : 'Never used'}
                                </p>
                            </div>
                            {/* Only once hydrated: pressed before then, it would do nothing */}
                            {hydrated && canBlock && (
                                <Button
                                    variant="outline"
                                    disabled={busy}
                                    focusableWhenDisabled
                                    onClick={event => {
                                        pressed.current = event.currentTarget;
                                        setFailure('');
                                        setDone('');
                                        if (key.blocked) void change(item, false);
                                        else setBlocking(item);
                                    }}
                                >
                                    {key.blocked ? 'Unblock' : 'Block'}
                                    <span className="sr-only">
                                        {' '}
                                        {key.name} ({key.prefix})
                                    </span>
                                </Button>
                            )}
                        </li>
                    );
                })}
            </ul>
            <AccountStatus>{done}</AccountStatus>
            {blocking === null && failure && <AccountAlert>{failure}</AccountAlert>}
            <AlertDialog.Root
                open={blocking !== null}
                // Not closed while it blocks, so the outcome is never missed
                onOpenChange={next => {
                    if (busy || next) return;
                    setBlocking(null);
                    setFailure('');
                }}
            >
                <AlertDialog.Portal>
                    <AlertDialog.Backdrop className={dialogBackdrop} />
                    <AlertDialog.Popup
                        // Opened by one of many buttons rather than a trigger, so focus goes back to the one pressed
                        finalFocus={pressed}
                        className={cn(dialogPopup, 'grid max-w-md gap-3 overflow-y-auto p-4')}
                    >
                        <AlertDialog.Title className="text-lg font-semibold break-words">
                            Block {blocking?.key.name}?
                        </AlertDialog.Title>
                        <AlertDialog.Description className={quietNote}>
                            Every request to the public API with this key is refused until a Moderator or Admin unblocks
                            it. {blocking?.username}’s account and other keys aren’t affected.
                        </AlertDialog.Description>
                        {failure && <AccountAlert>{failure}</AccountAlert>}
                        <div className="flex flex-wrap gap-2">
                            {/* Focusable while it sends, so focus isn't dropped */}
                            <Button
                                disabled={busy}
                                focusableWhenDisabled
                                onClick={() => blocking && change(blocking, true)}
                            >
                                Block key
                            </Button>
                            <AlertDialog.Close render={<Button variant="outline" disabled={busy} />}>
                                Cancel
                            </AlertDialog.Close>
                        </div>
                    </AlertDialog.Popup>
                </AlertDialog.Portal>
            </AlertDialog.Root>
        </div>
    );
}
