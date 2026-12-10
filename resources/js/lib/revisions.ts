export function savedOn(timestamp: string): string {
    return `Saved ${dayOf(timestamp)}`;
}

export function dayOf(timestamp: string): string {
    return new Date(timestamp).toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'long',
        year: 'numeric',
        timeZone: 'UTC',
    });
}
