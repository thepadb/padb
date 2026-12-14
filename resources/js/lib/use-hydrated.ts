import { useEffect, useState } from 'react';

/** True once React has taken over the server's markup, so buttons do something when pressed. */
export function useHydrated() {
    const [hydrated, setHydrated] = useState(false);
    useEffect(() => setHydrated(true), []);
    return hydrated;
}
