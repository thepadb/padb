// Deleting your account, from settings or, part way through a deletion, the welcome page: an alert dialog says what
// stays and what goes before anything is deleted. See ADR 0013
import { AlertDialog } from '@base-ui/react/alert-dialog';
import { Link, useLocation, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { useState } from 'react';
import { AccountAlert } from '@/components/account-form';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { deleteAccount } from '@/lib/delete-account';
import { useAccountAction } from '@/lib/use-account-action';
import { useHydrated } from '@/lib/use-hydrated';

/** What deleting answers: nothing once done, or why not, and whether signing in again would let it. */
type Deletion = () => Promise<{ failure: string; signInAgain?: true } | undefined>;

/** Delete account and its dialog; `send` deletes the account, swapped only by `/dev/components`, which must never. */
export function DeleteAccount({ send = deleteAccount }: { send?: Deletion }) {
    const router = useRouter();
    const hydrated = useHydrated();
    const [open, setOpen] = useState(false);
    const { pathname } = useLocation();
    const { busy, failure, run } = useAccountAction();
    const [signInAgain, setSignInAgain] = useState(false);
    const confirmDelete = async () => {
        const deleted = await run(
            async () => ({ error: (await send()) ?? null }),
            refused => {
                setSignInAgain(!!refused.signInAgain);
                return refused.failure;
            },
        );
        if (!deleted) return;
        setOpen(false);
        await router.navigate({ to: '/' });
        await router.invalidate();
    };
    return (
        <>
            <p className={quietNote}>Any edits you've made stay published, but no longer linked to you.</p>
            <div className="mt-4">
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && (
                    <AlertDialog.Root
                        open={open}
                        // Not closed while it deletes, so the outcome is never missed
                        onOpenChange={next => busy || setOpen(next)}
                    >
                        <AlertDialog.Trigger render={<Button variant="outline" />}>Delete account</AlertDialog.Trigger>
                        <AlertDialog.Portal>
                            <AlertDialog.Backdrop className={dialogBackdrop} />
                            <AlertDialog.Popup className={cn(dialogPopup, 'grid max-w-md gap-3 overflow-y-auto p-4')}>
                                <AlertDialog.Title className="text-lg font-semibold">
                                    Delete your account?
                                </AlertDialog.Title>
                                <AlertDialog.Description render={<div className="grid gap-2 text-muted-foreground" />}>
                                    <p>
                                        Any edits you've made stay published, but are no longer linked to you: they show
                                        under a username starting deleted-.
                                    </p>
                                    <p>
                                        Your email, password and passkeys are deleted, and you're signed out everywhere.
                                        This can't be undone.
                                    </p>
                                </AlertDialog.Description>
                                <AccountAlert>{failure}</AccountAlert>
                                {/* Signing in again makes a fresh session, then comes back here */}
                                {signInAgain && (
                                    <Link
                                        to="/sign-in"
                                        search={{ redirect: pathname }}
                                        className={cn(textLink, touchTarget, 'justify-self-start text-sm')}
                                    >
                                        Sign in again
                                    </Link>
                                )}
                                <div className="flex flex-wrap gap-2">
                                    {/* Focusable while it sends, so focus isn't dropped */}
                                    <Button
                                        variant="destructive"
                                        disabled={busy}
                                        focusableWhenDisabled
                                        onClick={confirmDelete}
                                    >
                                        Delete account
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
        </>
    );
}
