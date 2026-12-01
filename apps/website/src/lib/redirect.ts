/** `value` if it is a path on this site, so a link can't send someone elsewhere afterwards; otherwise nothing. */
export function pathOnThisSite(value: unknown): string | undefined {
    return typeof value === 'string' && value.startsWith('/') && !value.startsWith('//') && !value.startsWith('/\\')
        ? value
        : undefined;
}
