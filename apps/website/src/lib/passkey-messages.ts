// What adding, listing and signing in with passkeys says, from Better Auth's passkey errors. See ADR 0013
import { type AuthError, failureMessage } from '@/lib/account-messages';

/** Why adding a passkey in settings failed, worded to say what to do next. */
export function addPasskeyFailure(error: AuthError): string {
    if (error.code === 'ERROR_AUTHENTICATOR_PREVIOUSLY_REGISTERED') return 'That passkey is already added.';
    // Adding one needs a recent sign-in, as Better Auth's fresh session check asks
    if (error.status === 401 || error.status === 403) return 'Sign in again, then add your passkey.';
    // The browser's own failures, cancelling included, all come back as 400s with no response from the server
    if (error.status === 400) return "The passkey wasn't added. Try again.";
    return failureMessage(error);
}

/** Why signing in with a passkey failed. */
export function passkeySignInFailure(error: AuthError): string {
    // A passkey removed in settings stays on the device, so it can still be offered
    if (error.code === 'PASSKEY_NOT_FOUND') return "That passkey isn't on any PADB account. Sign in another way.";
    return failureMessage(error, "You weren't signed in. Try again, or sign in another way.");
}

/** What settings says once a passkey called `name` is added. */
export const passkeyAdded = (name: string) => `${name} added. Use it next time you sign in.`;

/** What settings says once a passkey called `name` is removed. */
export const passkeyRemoved = (name: string) => `${name} removed. It can no longer sign you in.`;

/** When a passkey was added, in the browser's own time zone. */
export function passkeyAddedOn(createdAt: Date): string {
    return `Added ${createdAt.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' })}`;
}
