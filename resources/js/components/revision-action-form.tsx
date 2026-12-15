import { Form as BaseForm } from '@base-ui/react/form';
import type { ReactNode } from 'react';
import { useTermsGate, useTermsSubmission } from '@/components/terms-gate';

export function RevisionActionForm({
    action,
    label,
    className,
    preserveState,
    onDone,
    children,
}: {
    action: string;
    label?: string;
    className?: string;
    preserveState?: boolean;
    onDone?: (data: Record<string, FormDataEntryValue>) => void;
    children: (state: { errors: Record<string, string>; processing: boolean }) => ReactNode;
}) {
    const { whenAccepted } = useTermsGate();
    const { submit, errors, processing } = useTermsSubmission(action);
    return (
        <BaseForm
            aria-label={label}
            className={className}
            errors={errors}
            noValidate
            onSubmit={event => {
                event.preventDefault();
                if (processing) return;
                const data = Object.fromEntries(new FormData(event.currentTarget));
                whenAccepted(() =>
                    submit(data, {
                        preserveScroll: preserveState,
                        preserveState,
                        onSuccess: () => onDone?.(data),
                    }),
                );
            }}
        >
            {children({ errors, processing })}
        </BaseForm>
    );
}
