// An account's ban on its profile, for Moderators and Admins only: whether it's banned, when and by whom, and Ban, which
// asks first in an alert dialog, or Unban, when they may. See ADR 0013 and docs/agents/design.md
import { AlertDialog } from '@base-ui/react/alert-dialog';
import type { Moderation } from '@padb/api-client/internal';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { bannedOn } from '@/lib/contributors';
import { type ModerationResult, banContributor, unbanContributor } from '@/lib/moderation';
import { useHydrated } from '@/lib/use-hydrated';

/** Sends a ban or an unban of a username. */
type Send = (username: string) => Promise<ModerationResult>;

/**
 * Whether `username` is banned, and Ban or Unban, for the Moderation section of their profile, showing `moderation` as
 * the API gives it. Once a ban or unban answers, `onChanged` reloads it. `ban` and `unban` send them, swapped only by
 * `/dev/components`, which must never.
 */
export function BanControls({
    username,
    moderation,
    onChanged,
    ban = username => banContributor({ data: username }),
    unban = username => unbanContributor({ data: username }),
}: {
    username: string;
    moderation: Moderation;
    onChanged: () => Promise<void>;
    ban?: Send;
    unban?: Send;
}) {
    const hydrated = useHydrated();
    const section = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState('');
    const [done, setDone] = useState('');
    // Set once a ban is done, so closing the dialog then moves focus to the section, as Ban has gone
    const banDone = useRef(false);
    const { banned_at: bannedAt, banned_by: bannedBy } = moderation;
    const banned = bannedAt !== null;
    const change = async (banning: boolean) => {
        const send = banning ? ban : unban;
        setBusy(true);
        setFailure('');
        setDone('');
        const result = await send(username).catch(() => ({ failure: 'Something went wrong. Try again.' }));
        if ('failure' in result) {
            setBusy(false);
            return setFailure(result.failure);
        }
        banDone.current = banning;
        setOpen(false);
        await onChanged();
        setBusy(false);
        setDone(
            banning
                ? `${username} is banned. Their next save will be refused.`
                : `${username} is no longer banned. Their next save will succeed.`,
        );
        // The button pressed goes, so focus moves to the section, whose status says what happened
        section.current?.focus();
    };
    return (
        // Focusable from script only, so focus has somewhere to go once Ban or Unban goes
        <div ref={section} tabIndex={-1} className="grid justify-items-start gap-3 outline-none">
            <p className="text-sm">
                {bannedAt === null ? (
                    'Not banned.'
                ) : (
                    <>
                        {bannedOn(bannedAt)}
                        {bannedBy && (
                            <>
                                {' by '}
                                <ContributorLink username={bannedBy} />
                            </>
                        )}
                        . Their saves are refused until they’re unbanned.
                    </>
                )}
            </p>
            <AccountStatus>{done}</AccountStatus>
            {!open && <AccountAlert>{failure}</AccountAlert>}
            {/* Only once hydrated: pressed before then, it would do nothing. Only to whoever may, as the API says */}
            {hydrated && moderation.can_ban && banned && (
                <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={() => change(false)}>
                    Unban
                    <span className="sr-only"> {username}</span>
                </Button>
            )}
            {hydrated && moderation.can_ban && !banned && (
                <AlertDialog.Root
                    open={open}
                    // Not closed while it bans, so the outcome is never missed
                    onOpenChange={next => {
                        if (busy) return;
                        setOpen(next);
                        setFailure('');
                    }}
                >
                    <AlertDialog.Trigger render={<Button variant="outline" />}>
                        Ban
                        <span className="sr-only"> {username}</span>
                    </AlertDialog.Trigger>
                    <AlertDialog.Portal>
                        <AlertDialog.Backdrop className={dialogBackdrop} />
                        <AlertDialog.Popup
                            // Ban goes once it's done, so focus moves to the section instead; Cancel gives it back
                            finalFocus={() => (banDone.current ? section.current : true)}
                            className={cn(dialogPopup, 'grid max-w-md gap-3 overflow-y-auto p-4')}
                        >
                            <AlertDialog.Title className="text-lg font-semibold break-words">
                                Ban {username}?
                            </AlertDialog.Title>
                            <AlertDialog.Description className={quietNote}>
                                They can still sign in and read, but every save of theirs is refused, from their next
                                one, until a Moderator or Admin unbans them. Their edits so far stay.
                            </AlertDialog.Description>
                            <AccountAlert>{failure}</AccountAlert>
                            <div className="flex flex-wrap gap-2">
                                {/* Focusable while it sends, so focus isn't dropped */}
                                <Button disabled={busy} focusableWhenDisabled onClick={() => change(true)}>
                                    Ban
                                </Button>
                                <AlertDialog.Close render={<Button variant="outline" disabled={busy} />}>
                                    Cancel
                                </AlertDialog.Close>
                            </div>
                        </AlertDialog.Popup>
                    </AlertDialog.Portal>
                </AlertDialog.Root>
            )}
        </div>
    );
}
