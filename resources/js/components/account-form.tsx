import { Form } from '@base-ui/react/form';
import type { RequestPayload, VisitOptions } from '@inertiajs/core';
import { router } from '@inertiajs/react';
import { type ComponentProps, type ReactNode, useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useHydrated } from '@/lib/use-hydrated';

type AccountErrors = Record<string, string>;

export function AccountForm({
    action,
    children,
    fieldErrors = errors => errors,
    options,
    resetOnSuccess,
    onStart,
    onFinish,
    onSuccess,
    ...props
}: Pick<ComponentProps<'form'>, 'aria-label' | 'className'> &
    Pick<VisitOptions, 'onStart' | 'onFinish' | 'onSuccess'> & {
        action: string;
        children: (state: { errors: AccountErrors; processing: boolean; recentlySuccessful: boolean }) => ReactNode;
        fieldErrors?: (errors: AccountErrors) => AccountErrors;
        options?: Pick<VisitOptions, 'preserveState' | 'preserveScroll'>;
        resetOnSuccess?: boolean;
    }) {
    const [errors, setErrors] = useState<AccountErrors>({});
    const [processing, setProcessing] = useState(false);
    const [succeededAt, setSucceededAt] = useState<number>();
    useEffect(() => {
        if (succeededAt === undefined) return;
        const timeout = window.setTimeout(() => setSucceededAt(undefined), 2000);
        return () => window.clearTimeout(timeout);
    }, [succeededAt]);
    return (
        <Form
            {...props}
            action={action}
            method="post"
            noValidate
            errors={fieldErrors(errors)}
            onSubmit={event => {
                event.preventDefault();
                if (processing) return;
                const form = event.currentTarget;
                const data = Object.fromEntries(new FormData(form));
                router.post<RequestPayload>(action, data, {
                    ...options,
                    onStart: visit => {
                        setProcessing(true);
                        setSucceededAt(undefined);
                        onStart?.(visit);
                    },
                    onFinish: visit => {
                        setProcessing(false);
                        onFinish?.(visit);
                    },
                    onError: setErrors,
                    onSuccess: page => {
                        setErrors({});
                        setSucceededAt(Date.now());
                        if (resetOnSuccess) form.reset();
                        return onSuccess?.(page);
                    },
                });
            }}
        >
            {children({ errors, processing, recentlySuccessful: succeededAt !== undefined })}
        </Form>
    );
}

export function AccountSubmit({
    processing,
    disabled,
    children,
}: {
    processing: boolean;
    disabled?: boolean;
    children: ReactNode;
}) {
    const hydrated = useHydrated();
    return hydrated ? (
        <Button type="submit" className="justify-self-start" disabled={processing || disabled}>
            {children}
        </Button>
    ) : null;
}

export function AccountEmail(props: Omit<ComponentProps<typeof Input>, 'type' | 'inputMode' | 'name'>) {
    return (
        <Field name="email">
            <FieldLabel className="flex-col">
                Email address
                <Input autoComplete="username" {...props} type="text" inputMode="email" name="email" />
            </FieldLabel>
            <FieldError role="alert" />
        </Field>
    );
}

export function AccountAlert({ children, ...props }: ComponentProps<'p'>) {
    return (
        <p {...props} role="alert" className={`text-destructive ${props.className ?? ''}`}>
            {children}
        </p>
    );
}

export function NewAccountPassword({ value, onChange }: Pick<ComponentProps<typeof Input>, 'value' | 'onChange'>) {
    return (
        <Field name="password">
            <FieldLabel>New password</FieldLabel>
            <Input
                name="password"
                type="password"
                autoComplete="new-password"
                value={value}
                onChange={onChange}
                required
            />
            <FieldError role="alert" />
        </Field>
    );
}

export function AccountStatus({ children }: { children: ReactNode }) {
    return (
        <p role="status" className="text-sm">
            {children}
        </p>
    );
}
