// Whether an account is in review on its profile, for Moderators and Admins only, and Promote, or Demote, which asks
// first in an alert dialog, calling the same promote and Demote as the review page. Never on their own profile, as on
// the review page. See ADR 0013 and docs/agents/design.md
import { AlertDialog } from '@base-ui/react/alert-dialog';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { demoteContributor, type ModerationResult, promoteContributor } from '@/lib/moderation';
import { useHydrated } from '@/lib/use-hydrated';

/** Sends a promotion or a Demotion of a username. */
type Send = (username: string) => Promise<ModerationResult>;

/**
 * Whether `username` is in review, as `inReview` says, and Promote or Demote when `changes` says the viewer may. Once
 * either answers, `onChanged` reloads the profile. `promote` and `demote` send them, swapped only by `/dev/components`,
 * which must never.
 */
export function ReviewStandingControls({
    username,
    inReview,
    changes,
    onChanged,
    promote = username => promoteContributor({ data: username }),
    demote = username => demoteContributor({ data: username }),
}: {
    username: string;
    inReview: boolean;
    changes: boolean;
    onChanged: () => Promise<void>;
    promote?: Send;
    demote?: Send;
}) {
    const hydrated = useHydrated();
    const section = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState('');
    const [done, setDone] = useState('');
    // Set once a Demotion is done, so closing the dialog then moves focus to the section, as Demote has gone
    const demoteDone = useRef(false);
    const change = async (demoting: boolean) => {
        const send = demoting ? demote : promote;
        setBusy(true);
        setFailure('');
        setDone('');
        const result = await send(username).catch(() => ({ failure: 'Something went wrong. Try again.' }));
        if ('failure' in result) {
            setBusy(false);
            return setFailure(result.failure);
        }
        demoteDone.current = demoting;
        setOpen(false);
        await onChanged();
        setBusy(false);
        setDone(
            demoting
                ? `${username} is Demoted. Their next save will be Pending.`
                : `${username} has passed review. Their next save goes live; any Pending Revisions stay Pending.`,
        );
        // The button pressed goes, so focus moves to the section, whose status says what happened
        section.current?.focus();
    };
    return (
        // Focusable from script only, so focus has somewhere to go once Promote or Demote goes
        <div ref={section} tabIndex={-1} className="grid justify-items-start gap-3 outline-none">
            <p className="text-sm">
                {inReview
                    ? 'In review. Their saves are Pending until they pass.'
                    : 'Passed review. Their saves go live.'}
            </p>
            <AccountStatus>{done}</AccountStatus>
            {!open && <AccountAlert>{failure}</AccountAlert>}
            {/* Only once hydrated: pressed before then, it would do nothing */}
            {hydrated && changes && inReview && (
                <Button variant="outline" disabled={busy} focusableWhenDisabled onClick={() => change(false)}>
                    Promote
                    <span className="sr-only"> {username}</span>
                </Button>
            )}
            {hydrated && changes && !inReview && (
                <AlertDialog.Root
                    open={open}
                    // Not closed while it Demotes, so the outcome is never missed
                    onOpenChange={next => {
                        if (busy) return;
                        setOpen(next);
                        setFailure('');
                    }}
                >
                    <AlertDialog.Trigger render={<Button variant="outline" />}>
                        Demote
                        <span className="sr-only"> {username}</span>
                    </AlertDialog.Trigger>
                    <AlertDialog.Portal>
                        <AlertDialog.Backdrop className={dialogBackdrop} />
                        <AlertDialog.Popup
                            // Demote goes once it's done, so focus moves to the section instead; Cancel gives it back
                            finalFocus={() => (demoteDone.current ? section.current : true)}
                            className={cn(dialogPopup, 'grid max-w-md gap-3 overflow-y-auto p-4')}
                        >
                            <AlertDialog.Title className="text-lg font-semibold break-words">
                                Demote {username}?
                            </AlertDialog.Title>
                            <AlertDialog.Description className={quietNote}>
                                Their saves are Pending from their next one, until enough are Accepted or a Moderator or
                                Admin promotes them. Their edits so far stay.
                            </AlertDialog.Description>
                            <AccountAlert>{failure}</AccountAlert>
                            <div className="flex flex-wrap gap-2">
                                {/* Focusable while it sends, so focus isn't dropped */}
                                <Button disabled={busy} focusableWhenDisabled onClick={() => change(true)}>
                                    Demote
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
