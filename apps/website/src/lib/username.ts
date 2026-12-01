// A Contributor's public username, checked as the API checks it, so the form can say what's wrong before sending.

/** What's wrong with `username`, or undefined when the API would take it, but for being taken. */
export function usernameProblem(username: string): string | undefined {
    if (username.length < 3 || username.length > 30) return 'Use 3 to 30 characters.';
    if (!/^[A-Za-z0-9_-]+$/.test(username)) return 'Use only letters, numbers, _ and -.';
    // Reserved in any case; the API keeps usernames unique ignoring case
    const lower = username.toLowerCase();
    if (['system', 'admin', 'moderator', 'padb'].includes(lower) || lower.startsWith('deleted-')) {
        return 'That username is reserved. Choose another.';
    }
    return undefined;
}
