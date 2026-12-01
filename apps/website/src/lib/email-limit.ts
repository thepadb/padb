// How many emails one address may be sent, whoever asks: Better Auth's own rate limits count per client address, so
// on their own, someone asking from many addresses could flood one inbox.

/**
 * A check, kept in memory as there is one website container (#29), that allows at most `max` emails to an address,
 * in any case, within `windowMs`, counting only those it allows.
 */
export function emailLimit({
    max,
    windowMs,
    now = Date.now,
}: {
    max: number;
    windowMs: number;
    now?: () => number;
}): (address: string) => boolean {
    const sent = new Map<string, Array<number>>();
    return address => {
        const time = now();
        const recent = (times: Array<number>) => times.filter(at => time - at < windowMs);
        // Forgets addresses whose emails have all left the window, so it never grows without bound
        if (sent.size > 10_000) {
            for (const [key, times] of sent) if (recent(times).length === 0) sent.delete(key);
        }
        const key = address.toLowerCase();
        const times = recent(sent.get(key) ?? []);
        if (times.length >= max) return false;
        sent.set(key, [...times, time]);
        return true;
    };
}
