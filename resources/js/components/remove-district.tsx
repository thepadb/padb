import { AlertDialog } from '@base-ui/react/alert-dialog';
import { Field as FieldPrimitive } from '@base-ui/react/field';
import { AccountAlert } from '@/components/account-form';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { RevisionActionForm } from '@/components/revision-action-form';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
import { reject } from '@/generated/routes/review';
import { MAX_REASON_LENGTH } from '@/lib/review';
import { useHydrated } from '@/lib/use-hydrated';

export function RemoveDistrict({ revision }: { revision: string }) {
    const hydrated = useHydrated();
    if (!hydrated) return null;
    return (
        <AlertDialog.Root>
            <AlertDialog.Trigger render={<Button variant="outline" />}>Remove District</AlertDialog.Trigger>
            <AlertDialog.Portal>
                <AlertDialog.Backdrop className={dialogBackdrop} />
                <AlertDialog.Popup className={`${dialogPopup} max-w-md overflow-auto p-4`}>
                    <AlertDialog.Title className="font-semibold">Remove this District?</AlertDialog.Title>
                    <AlertDialog.Description className={`${quietNote} mt-2`}>
                        The District will stop appearing on its Resort and in the API list. Its public Revision history
                        will stay available.
                    </AlertDialog.Description>
                    <RevisionActionForm action={reject.url({ revision })} className="mt-4 grid gap-3" preserveState>
                        {({ errors, processing }) => (
                            <>
                                {errors.revision && <AccountAlert>{errors.revision}</AccountAlert>}
                                <Field name="reason">
                                    <FieldLabel>Public reason (optional)</FieldLabel>
                                    <FieldPrimitive.Control
                                        name="reason"
                                        render={<Textarea />}
                                        maxLength={MAX_REASON_LENGTH}
                                    />
                                    <FieldError />
                                </Field>
                                <div className="flex flex-wrap justify-end gap-2">
                                    <AlertDialog.Close render={<Button variant="outline" disabled={processing} />}>
                                        Cancel
                                    </AlertDialog.Close>
                                    <Button type="submit" variant="destructive" disabled={processing}>
                                        Remove District
                                    </Button>
                                </div>
                            </>
                        )}
                    </RevisionActionForm>
                </AlertDialog.Popup>
            </AlertDialog.Portal>
        </AlertDialog.Root>
    );
}
