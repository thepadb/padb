// See ADR 0013.
import { Dialog } from '@base-ui/react/dialog';
import type { RequestPayload, VisitOptions } from '@inertiajs/core';
import { router, usePage } from '@inertiajs/react';
import { cn } from 'cn';
import { createContext, type ReactNode, useContext, useEffect, useEffectEvent, useRef, useState } from 'react';
import { AccountAlert, AccountForm, AccountSubmit } from '@/components/account-form';
import { ContributorTerms } from '@/components/contributor-terms';
import { dialogBackdrop, dialogPopup } from '@/components/dialog';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { accept_terms as acceptTerms } from '@/generated/routes/onboarding';
import type { SharedProps } from '@/generated/types';

type Resume = () => void;
type DraftData = Exclude<RequestPayload, FormData>;
type Draft = { page: string; viewer: string; action: string; data: DraftData };
type Gate = {
    ask: (resume: Resume) => void;
    whenAccepted: (resume: Resume) => void;
    draft: Draft | null;
    clearDraft: (action: string) => void;
};
const TermsGate = createContext<Gate | null>(null);
const draftKey = 'padb:terms-draft';

export function TermsGateProvider({ children }: { children: ReactNode }) {
    const { props, url } = usePage<SharedProps>();
    const [interrupted, setInterrupted] = useState<Resume | null>(null);
    const [accepting, setAccepting] = useState(false);
    const [draft, setDraft] = useState<Draft | null>(null);
    const resumeOnClose = useRef<Resume | null>(null);
    const ask = (resume: Resume) => setInterrupted(() => resume);
    const cancel = () => setInterrupted(null);
    const viewer = props.viewer?.email;
    const needsTerms = props.viewer?.needsTerms;
    useEffect(() => {
        try {
            const saved = sessionStorage.getItem(draftKey);
            if (!saved) return;
            sessionStorage.removeItem(draftKey);
            const draft: Draft = JSON.parse(saved);
            if (needsTerms && draft.page === url && draft.viewer === viewer) setDraft(draft);
        } catch {
            // The form still works when browser storage is unavailable.
        }
    }, [url, viewer, needsTerms]);
    return (
        <TermsGate.Provider
            value={{
                ask,
                whenAccepted: resume => (needsTerms ? ask(resume) : resume()),
                draft,
                clearDraft: action => setDraft(current => (current?.action === action ? null : current)),
            }}
        >
            {children}
            <TermsDialog
                open={interrupted !== null}
                termsVersion={props.termsVersion}
                onCancel={cancel}
                accepting={accepting}
                onClosed={() => {
                    const resume = resumeOnClose.current;
                    resumeOnClose.current = null;
                    resume?.();
                }}
            >
                <AcceptTermsForm
                    termsVersion={props.termsVersion}
                    redirect={url}
                    className="border-t p-4"
                    onCancel={cancel}
                    onProcessingChange={setAccepting}
                    onAccepted={() => {
                        resumeOnClose.current = interrupted;
                        cancel();
                    }}
                />
            </TermsDialog>
        </TermsGate.Provider>
    );
}

export function useTermsGate() {
    const gate = useContext(TermsGate);
    if (!gate) throw new Error('The terms gate needs a TermsGateProvider.');
    return gate;
}

export function useTermsPost() {
    const { ask } = useTermsGate();
    const { track } = useTermsDraftTracking();
    return (url: string, data: DraftData, options: VisitOptions) => {
        const submit = (retry: boolean) =>
            router.post(url, data, {
                ...options,
                ...track(url, data, options),
                onError: errors => {
                    if (retry && errors.terms_outdated) ask(() => submit(false));
                    else options.onError?.(errors);
                },
            });
        submit(true);
    };
}

export function useTermsSubmission(action: string) {
    const post = useTermsPost();
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);
    const submit = (data: DraftData, options: Pick<VisitOptions, 'preserveScroll' | 'preserveState' | 'onSuccess'>) =>
        post(action, data, {
            ...options,
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: setErrors,
            onSuccess: page => {
                setErrors({});
                return options.onSuccess?.(page);
            },
        });
    return { submit, errors, setErrors, processing };
}

export function useTermsDraftTracking() {
    const { url, props } = usePage<SharedProps>();
    const stop = useRef<Resume | undefined>(undefined);
    useEffect(() => () => stop.current?.(), []);
    return {
        track: (action: string, data: DraftData, options?: VisitOptions): VisitOptions => ({
            onStart: visit => {
                stop.current?.();
                const viewer = props.viewer?.email;
                if (viewer) {
                    stop.current = router.on('location', event => {
                        if (!event.detail.versionChange) return;
                        try {
                            sessionStorage.setItem(draftKey, JSON.stringify({ page: url, viewer, action, data }));
                        } catch {
                            // The form still works when browser storage is unavailable.
                        }
                    });
                }
                options?.onStart?.(visit);
            },
            onFinish: visit => {
                stop.current?.();
                stop.current = undefined;
                options?.onFinish?.(visit);
            },
        }),
    };
}

export function useTermsDraft(action: string) {
    const { draft, clearDraft } = useTermsGate();
    return {
        data: draft?.action === action ? draft.data : undefined,
        discard: () => clearDraft(action),
    };
}

export function useResumeTermsDraft(action: string, resume: (data: DraftData) => void) {
    const { ask } = useTermsGate();
    const { data } = useTermsDraft(action);
    const offer = useEffectEvent((draft: DraftData) => ask(() => resume(draft)));
    useEffect(() => {
        if (data) offer(data);
    }, [data]);
}

export function draftText(data: DraftData | undefined, field: string) {
    const value = data?.[field];
    return typeof value === 'string' ? value : undefined;
}

export function TermsDialog({
    open,
    termsVersion,
    onCancel,
    accepting = false,
    onClosed,
    children,
}: {
    open: boolean;
    termsVersion: string;
    onCancel: () => void;
    accepting?: boolean;
    onClosed?: () => void;
    children: ReactNode;
}) {
    return (
        <Dialog.Root
            open={open}
            onOpenChange={(next, event) => {
                if (!next) {
                    if (accepting) event.cancel();
                    else onCancel();
                }
            }}
            onOpenChangeComplete={next => {
                if (!next) onClosed?.();
            }}
        >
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
                    {children}
                </Dialog.Popup>
            </Dialog.Portal>
        </Dialog.Root>
    );
}

export function AcceptTermsForm({
    termsVersion,
    redirect,
    className,
    onCancel,
    onAccepted,
    onProcessingChange,
}: {
    termsVersion: string;
    redirect: string;
    className?: string;
    onCancel?: () => void;
    onAccepted?: () => void;
    onProcessingChange?: (processing: boolean) => void;
}) {
    return (
        <AccountForm
            action={acceptTerms.url()}
            aria-label="Accept the contributor terms"
            className={cn('grid gap-3', className)}
            options={{ preserveScroll: !!onCancel }}
            onSuccess={onAccepted}
            onStart={() => onProcessingChange?.(true)}
            onFinish={() => onProcessingChange?.(false)}
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="terms_version" value={termsVersion} />
                    <input type="hidden" name="redirect" value={redirect} />
                    {errors.terms_version && <AccountAlert>{errors.terms_version}</AccountAlert>}
                    <div className="flex flex-wrap gap-2">
                        <AccountSubmit processing={processing}>Accept and continue</AccountSubmit>
                        {onCancel && (
                            <Button type="button" variant="outline" disabled={processing} onClick={onCancel}>
                                Cancel
                            </Button>
                        )}
                    </div>
                </>
            )}
        </AccountForm>
    );
}
