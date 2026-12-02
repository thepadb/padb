// What the account pages and their emails say, shared by the server's emails and the browser's pages.

/** How long an emailed link works, in Better Auth's seconds and in words for emails and pages. */
type Lifetime = { seconds: number; words: string };

export const signInLinkLifetime: Lifetime = { seconds: 5 * 60, words: '5 minutes' };
export const resetLinkLifetime: Lifetime = { seconds: 60 * 60, words: 'an hour' };

/** What an account form says when Better Auth's rate limit refuses it (429). */
export const tooManyTries = 'Too many tries. Wait a minute, then try again.';

/** What a page an emailed link opens says when the link can't be used: used up, out of date or cut short. */
export const linkUnusable = 'That link has expired or been used. Ask for a new one.';

/** An error from a Better Auth call: its HTTP status, and its code when it gave one. */
export type AuthError = { status: number; code?: string };

/** `tooManyTries` when Better Auth refused `error` for coming too often, otherwise `otherwise`. */
export function failureMessage(error: AuthError, otherwise = 'Something went wrong. Try again.'): string {
    return error.status === 429 ? tooManyTries : otherwise;
}
