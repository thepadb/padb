// Whether a session is recent enough for something that can't be undone, as Better Auth's `freshAge` judges it

/** Whether a session made at `createdAt` is under `freshAgeSeconds` old at `now`; any session is, with a fresh age of 0. */
export function signedInRecently(createdAt: Date, freshAgeSeconds: number, now = new Date()): boolean {
    return freshAgeSeconds === 0 || now.getTime() - createdAt.getTime() < freshAgeSeconds * 1000;
}
