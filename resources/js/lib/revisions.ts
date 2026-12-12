export function savedOn(timestamp: string): string {
    return `Saved ${new Date(timestamp).toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'long',
        year: 'numeric',
        timeZone: 'UTC',
    })}`;
}
