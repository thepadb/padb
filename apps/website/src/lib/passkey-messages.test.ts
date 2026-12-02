import { describe, expect, it } from 'vitest';
import { tooManyTries } from './account-messages';
import { addPasskeyFailure, passkeyAddedOn, passkeySignInFailure } from './passkey-messages';

describe('addPasskeyFailure', () => {
    it('says the passkey is already added when the authenticator holds one for this account', () => {
        expect(addPasskeyFailure({ status: 400, code: 'ERROR_AUTHENTICATOR_PREVIOUSLY_REGISTERED' })).toBe(
            'That passkey is already added.',
        );
    });

    it('says nothing was added when the browser or the person cancels', () => {
        for (const code of ['ERROR_CEREMONY_ABORTED', 'ERROR_PASSTHROUGH_SEE_CAUSE_PROPERTY']) {
            expect(addPasskeyFailure({ status: 400, code })).toBe("The passkey wasn't added. Try again.");
        }
    });

    it('asks them to sign in again when the session is too old to add one', () => {
        expect(addPasskeyFailure({ status: 403, code: 'SESSION_NOT_FRESH' })).toBe(
            'Sign in again, then add your passkey.',
        );
        expect(addPasskeyFailure({ status: 401 })).toBe('Sign in again, then add your passkey.');
    });

    it('says too many tries when rate limited', () => {
        expect(addPasskeyFailure({ status: 429 })).toBe(tooManyTries);
    });

    it('says something went wrong otherwise', () => {
        expect(addPasskeyFailure({ status: 500, code: 'UNKNOWN_ERROR' })).toBe('Something went wrong. Try again.');
    });
});

describe('passkeySignInFailure', () => {
    it('says a passkey on no account is not one of ours, as after it is removed', () => {
        expect(passkeySignInFailure({ status: 401, code: 'PASSKEY_NOT_FOUND' })).toBe(
            "That passkey isn't on any PADB account. Sign in another way.",
        );
    });

    it('says signing in did not finish when cancelled in the browser', () => {
        expect(passkeySignInFailure({ status: 400, code: 'AUTH_CANCELLED' })).toBe(
            "You weren't signed in. Try again, or sign in another way.",
        );
    });

    it('says too many tries when rate limited', () => {
        expect(passkeySignInFailure({ status: 429 })).toBe(tooManyTries);
    });
});

describe('passkeyAddedOn', () => {
    it('says when a passkey was added, as en-GB writes it', () => {
        expect(passkeyAddedOn(new Date(2026, 11, 2, 12))).toBe('Added 2 December 2026');
    });
});
