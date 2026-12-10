import { PasskeyError, PasskeyExistsError, ServerError, UserCancelledError } from '@laravel/passkeys';
import { describe, expect, it } from 'vitest';
import { addPasskeyFailure, passkeyAddedOn, passkeySignInFailure } from './passkey-messages';

describe('passkey messages', () => {
    it.each([
        [new PasskeyExistsError(), 'That passkey is already added.'],
        [new ServerError('Unable to register this passkey.', 422), 'That passkey is already added.'],
        [new UserCancelledError(), "The passkey wasn't added. Try again."],
        [new ServerError('Forbidden', 403), 'Sign in again, then add your passkey.'],
        [new ServerError('Too Many Requests', 429), 'Too many tries. Wait a minute, then try again.'],
        [new PasskeyError('Unknown'), 'Something went wrong. Try again.'],
    ])('explains why registration failed (%s)', (error, message) => {
        expect(addPasskeyFailure(error)).toBe(message);
    });

    it.each([
        [new UserCancelledError(), "You weren't signed in. Try again, or sign in another way."],
        [
            new ServerError('Passkey not recognized. It may have been removed from your account.', 422),
            "That passkey isn't on any PADB account. Sign in another way.",
        ],
        [new ServerError('Too Many Requests', 429), 'Too many tries. Wait a minute, then try again.'],
        [new PasskeyError('Unknown'), "You weren't signed in. Try again, or sign in another way."],
    ])('explains why sign-in failed (%s)', (error, message) => {
        expect(passkeySignInFailure(error)).toBe(message);
    });

    it('labels the date a passkey was added', () => {
        expect(passkeyAddedOn(new Date(2026, 11, 10))).toBe('Added 10 December 2026');
    });
});
