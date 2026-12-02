// One account button's busy, failure and status state, around a Better Auth call
import { useState } from 'react';

/**
 * One account action's state, e.g. adding a passkey: whether it is sending, why it last failed and what it last did.
 * `run` clears both messages, sends, and on an error words it with `describeFailure`, returning whether it worked.
 */
export function useAccountAction() {
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState('');
    const [status, setStatus] = useState('');
    const run = async <E>(send: () => Promise<{ error: E | null }>, describeFailure: (error: E) => string) => {
        setFailure('');
        setStatus('');
        setBusy(true);
        try {
            const { error } = await send();
            if (error) setFailure(describeFailure(error));
            return !error;
        } finally {
            setBusy(false);
        }
    };
    return { busy, failure, status, setStatus, run };
}
