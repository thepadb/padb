import { Form as BaseForm } from '@base-ui/react/form';
import { type ReactNode, useState } from 'react';
import { useTermsGate, useTermsPost } from '@/components/terms-gate';

export function RevisionActionForm({
    action,
    label,
    className,
    children,
}: {
    action: string;
    label?: string;
    className?: string;
    children: (state: { errors: Record<string, string>; processing: boolean }) => ReactNode;
}) {
    const { whenAccepted } = useTermsGate();
    const post = useTermsPost();
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [processing, setProcessing] = useState(false);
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
                    post(action, data, {
                        onStart: () => setProcessing(true),
                        onFinish: () => setProcessing(false),
                        onError: setErrors,
                        onSuccess: () => setErrors({}),
                    }),
                );
            }}
        >
            {children({ errors, processing })}
        </BaseForm>
    );
}
