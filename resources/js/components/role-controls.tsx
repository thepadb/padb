// An account's role on its profile, in the Moderation section: who last changed it and when, for Moderators and
// Admins, and for Admins a role select, which asks first in an alert dialog before lowering it. See ADR 0013 and
// docs/agents/design.md
import { AlertDialog } from '@base-ui/react/alert-dialog';
import { cn } from 'cn';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { ContributorLink } from '@/components/contributor-link';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { ModerationResource, Role } from '@/generated/types';
import { aRole, lowers, roleChangedOn, roleLosses, roleName, roles } from '@/lib/contributors';
import { type ModerationSend, postModeration } from '@/lib/moderation';
import { useHydrated } from '@/lib/use-hydrated';

const roleItems = roles.map(role => ({ value: role, label: roleName(role) }));

export function RoleControls({
    username,
    role,
    moderation,
    send = postModeration,
}: {
    username: string;
    role: Role;
    moderation: ModerationResource;
    send?: ModerationSend;
}) {
    const hydrated = useHydrated();
    const trigger = useRef<HTMLButtonElement>(null);
    // The lower role chosen, awaiting confirming in the dialog
    const [lowering, setLowering] = useState<Role | null>(null);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState('');
    const [done, setDone] = useState('');
    const { role_changed_at: changedAt, role_changed_by: changedBy } = moderation;
    const change = async (next: Role) => {
        setBusy(true);
        setFailure('');
        setDone('');
        const failed = await send(username, 'role', { role: next });
        setBusy(false);
        if (failed) return setFailure(failed);
        setLowering(null);
        setDone(`${username} is now ${aRole(next)}. It takes effect from their next request.`);
    };
    const choose = (next: Role | null) => {
        // Not disabled while it sends, which would drop focus as the dialog gives it back, so ignored instead
        if (busy || next === null || next === role) return;
        if (lowers(role, next)) {
            setFailure('');
            return setLowering(next);
        }
        return change(next);
    };
    // Nothing to say to a Moderator about a role never changed since it was recorded
    if (changedAt === null && !moderation.can_change_role) return null;
    return (
        <div className="grid justify-items-start gap-3">
            {changedAt !== null && (
                <p className="text-sm">
                    <time dateTime={changedAt}>{roleChangedOn(changedAt)}</time>
                    {changedBy && (
                        <>
                            {' by '}
                            <ContributorLink username={changedBy} />
                        </>
                    )}
                    .
                </p>
            )}
            {/* Only once hydrated: chosen before then, it would do nothing */}
            {hydrated && moderation.can_change_role && (
                <>
                    <Field className="w-full max-w-xs">
                        <FieldLabel>Role</FieldLabel>
                        <Select items={roleItems} value={role} onValueChange={choose}>
                            <SelectTrigger ref={trigger}>
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent alignItemWithTrigger={false}>
                                {roleItems.map(item => (
                                    <SelectItem key={item.value} value={item.value}>
                                        {item.label}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    </Field>
                    <AccountStatus>{done}</AccountStatus>
                    {lowering === null && failure && <AccountAlert>{failure}</AccountAlert>}
                    <AlertDialog.Root
                        open={lowering !== null}
                        // Not closed while it changes the role, so the outcome is never missed
                        onOpenChange={next => {
                            if (busy || next) return;
                            setLowering(null);
                            setFailure('');
                        }}
                    >
                        <AlertDialog.Portal>
                            <AlertDialog.Backdrop className={dialogBackdrop} />
                            <AlertDialog.Popup
                                // Opened by the select rather than a trigger, so focus goes back to it by name
                                finalFocus={trigger}
                                className={cn(dialogPopup, 'grid max-w-md gap-3 overflow-y-auto p-4')}
                            >
                                <AlertDialog.Title className="text-lg font-semibold break-words">
                                    Make {username} {lowering && aRole(lowering)}?
                                </AlertDialog.Title>
                                <AlertDialog.Description className={quietNote}>
                                    They can no longer {lowering && roleLosses(role, lowering)}, from their next
                                    request. Their edits so far stay, and an Admin can raise their role again.
                                </AlertDialog.Description>
                                {failure && <AccountAlert>{failure}</AccountAlert>}
                                <div className="flex flex-wrap gap-2">
                                    {/* Focusable while it sends, so focus isn't dropped */}
                                    <Button
                                        disabled={busy}
                                        focusableWhenDisabled
                                        onClick={() => lowering && change(lowering)}
                                    >
                                        Lower role
                                    </Button>
                                    <AlertDialog.Close render={<Button variant="outline" disabled={busy} />}>
                                        Cancel
                                    </AlertDialog.Close>
                                </div>
                            </AlertDialog.Popup>
                        </AlertDialog.Portal>
                    </AlertDialog.Root>
                </>
            )}
        </div>
    );
}
