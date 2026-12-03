// Asking a Contributor on old contributor terms to accept the current ones before they edit, without leaving their
// edit: a dialog shows the terms, and accepting carries on with what it interrupted. See ADR 0013
import { Dialog } from '@base-ui/react/dialog';
import { Form } from '@base-ui/react/form';
import { useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import type * as React from 'react';
import { createContext, useContext, useState } from 'react';
import { AccountAlert } from '@/components/account-form';
import { ContributorTerms } from '@/components/contributor-terms';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { termsVersion } from '@/lib/terms';
import { acceptTerms } from '@/lib/terms-acceptance';
import { useHydrated } from '@/lib/use-hydrated';

/** What follows accepting: the edit the terms interrupted. */
type Then = () => unknown;

type TermsGate = {
    /** Does `then` now, or once they accept the current terms when they're on old ones. */
    whenAccepted: (then: Then) => void;
    /** Asks for the current terms whatever the page last knew, as after a save refused for them, then does `then`. */
    ask: (then: Then) => void;
};

const TermsGateContext = createContext<TermsGate | null>(null);

/** The gate around every page, and its one dialog; `outdated` is whether the viewer is on old terms as last loaded. */
export function TermsGateProvider({ outdated, children }: { outdated: boolean; children: React.ReactNode }) {
    const router = useRouter();
    const [interrupted, setInterrupted] = useState<{ then: Then } | null>(null);
    const ask = (then: Then) => setInterrupted({ then });
    const gate: TermsGate = { ask, whenAccepted: then => (outdated ? ask(then) : then()) };
    return (
        <TermsGateContext value={gate}>
            {children}
            <TermsDialog
                open={interrupted !== null}
                onCancel={() => setInterrupted(null)}
                onAccepted={async () => {
                    const then = interrupted?.then;
                    setInterrupted(null);
                    await router.invalidate();
                    await then?.();
                }}
            />
        </TermsGateContext>
    );
}

/** What accepting the current terms answers: nothing once recorded, or why not, in words for a person. */
type Acceptance = () => Promise<{ failure: string } | undefined>;

/**
 * The dialog asking for the current terms: their words, then "Accept and continue" and Cancel. `accept` records them,
 * swapped only by `/dev/components`, which must never.
 */
export function TermsDialog({
    open,
    onAccepted,
    onCancel,
    accept,
}: {
    open: boolean;
    onAccepted: () => Promise<unknown>;
    onCancel: () => void;
    accept?: Acceptance;
}) {
    return (
        <Dialog.Root open={open} onOpenChange={next => next || onCancel()}>
            <Dialog.Portal>
                <Dialog.Backdrop className={dialogBackdrop} />
                <Dialog.Popup className={cn(dialogPopup, 'flex max-w-2xl flex-col')}>
                    <div className="border-b p-4">
                        <Dialog.Title className="text-lg font-semibold">
                            The contributor terms have changed
                        </Dialog.Title>
                        <Dialog.Description className="mt-1 text-muted-foreground">
                            Accept the new version to keep editing. Your edit stays as it is.
                        </Dialog.Description>
                    </div>
                    <div className="min-h-0 flex-1 overflow-y-auto p-4">
                        <p className={quietNote}>
                            Version <span className="tabular-nums">{termsVersion}</span>
                        </p>
                        <ContributorTerms className="mt-4" />
                    </div>
                    <AcceptTermsForm
                        className="border-t p-4"
                        accept={accept}
                        onCancel={onCancel}
                        onAccepted={onAccepted}
                    />
                </Dialog.Popup>
            </Dialog.Portal>
        </Dialog.Root>
    );
}

/** The terms gate the page sits in. */
export function useTermsGate(): TermsGate {
    const gate = useContext(TermsGateContext);
    if (!gate) throw new Error('useTermsGate needs a TermsGateProvider around it');
    return gate;
}

/** "Accept and continue", recording the current terms accepted with `accept`, then `onAccepted`; Cancel too when given. */
export function AcceptTermsForm({
    onAccepted,
    onCancel,
    accept = () => acceptTerms({ data: { termsVersion } }),
    className,
}: {
    onAccepted: () => Promise<unknown>;
    onCancel?: () => void;
    accept?: Acceptance;
    className?: string;
}) {
    const hydrated = useHydrated();
    const [failure, setFailure] = useState('');
    const [busy, setBusy] = useState(false);
    return (
        <Form
            aria-label="Accept the contributor terms"
            noValidate
            className={cn('grid gap-3', className)}
            onFormSubmit={async () => {
                setFailure('');
                setBusy(true);
                const result = await accept();
                setBusy(false);
                if (result) return setFailure(result.failure);
                await onAccepted();
            }}
        >
            <AccountAlert>{failure}</AccountAlert>
            {/* Only once hydrated: pressed before then, it would do nothing */}
            <div className="flex flex-wrap gap-2">
                {hydrated && (
                    <>
                        {/* Focusable while it sends, so focus isn't dropped */}
                        <Button type="submit" disabled={busy} focusableWhenDisabled>
                            Accept and continue
                        </Button>
                        {onCancel && (
                            <Button variant="outline" onClick={onCancel}>
                                Cancel
                            </Button>
                        )}
                    </>
                )}
            </div>
        </Form>
    );
}
