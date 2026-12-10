import { type PasskeyError, PasskeyExistsError, ServerError, UserCancelledError } from '@laravel/passkeys';

const rateLimited = 'Too many tries. Wait a minute, then try again.';

export function addPasskeyFailure(error: PasskeyError): string {
    if (error instanceof PasskeyExistsError) return 'That passkey is already added.';
    if (error instanceof UserCancelledError) return "The passkey wasn't added. Try again.";
    if (error instanceof ServerError) {
        if (error.status === 401 || error.status === 403) return 'Sign in again, then add your passkey.';
        if (error.status === 429) return rateLimited;
        if (error.status === 422 && error.message === 'Unable to register this passkey.') {
            return 'That passkey is already added.';
        }
    }
    return 'Something went wrong. Try again.';
}

export function passkeySignInFailure(error: PasskeyError): string {
    if (error instanceof ServerError) {
        if (error.status === 429) return rateLimited;
        if (error.status === 422 && error.message.startsWith('Passkey not recognized.')) {
            return "That passkey isn't on any PADB account. Sign in another way.";
        }
    }
    return "You weren't signed in. Try again, or sign in another way.";
}

export function passkeyAddedOn(createdAt: Date): string {
    return `Added ${createdAt.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' })}`;
}
