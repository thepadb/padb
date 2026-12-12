import { AlertDialog } from '@base-ui/react/alert-dialog';
import { Link } from '@inertiajs/react';
import { useState } from 'react';
import { AccountAlert, AccountForm } from '@/components/account-form';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { Section } from '@/components/sheet';
import { quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { useHydrated } from '@/lib/use-hydrated';

export function DeleteAccount({ returnTo }: { returnTo: string }) {
    const hydrated = useHydrated();
    const [open, setOpen] = useState(false);
    const [deleting, setDeleting] = useState(false);

    return (
        <Section title="Delete account" className="pb-0">
            <p className={quietNote}>Any edits you've made stay published, but no longer linked to you.</p>
            {hydrated && (
                <AlertDialog.Root open={open} onOpenChange={next => !deleting && setOpen(next)}>
                    <AlertDialog.Trigger render={<Button variant="outline" className="mt-3" />}>
                        Delete account
                    </AlertDialog.Trigger>
                    <AlertDialog.Portal>
                        <AlertDialog.Backdrop className={dialogBackdrop} />
                        <AlertDialog.Popup className={`${dialogPopup} max-w-md overflow-auto p-4`}>
                            <AlertDialog.Title className="font-semibold">Delete your account?</AlertDialog.Title>
                            <AlertDialog.Description className={`${quietNote} mt-2`}>
                                Any edits you've made stay published under a deleted username. Your email, password and
                                passkeys are removed, and you are signed out everywhere.
                            </AlertDialog.Description>
                            <AccountForm
                                action="/account/delete"
                                aria-label="Delete account"
                                onStart={() => setDeleting(true)}
                                onFinish={() => setDeleting(false)}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        {errors.reauthenticate && (
                                            <div className="mt-3">
                                                <AccountAlert>{errors.reauthenticate}</AccountAlert>
                                                <Link
                                                    href={`/sign-in?${new URLSearchParams({ redirect: returnTo })}`}
                                                    className={`${textLink} ${touchTarget}`}
                                                >
                                                    Sign in again
                                                </Link>
                                            </div>
                                        )}
                                        <div className="mt-4 flex flex-wrap justify-end gap-2">
                                            <AlertDialog.Close
                                                render={<Button variant="outline" disabled={processing} />}
                                            >
                                                Cancel
                                            </AlertDialog.Close>
                                            {!errors.reauthenticate && (
                                                <Button type="submit" variant="destructive" disabled={processing}>
                                                    Delete account
                                                </Button>
                                            )}
                                        </div>
                                    </>
                                )}
                            </AccountForm>
                        </AlertDialog.Popup>
                    </AlertDialog.Portal>
                </AlertDialog.Root>
            )}
        </Section>
    );
}
