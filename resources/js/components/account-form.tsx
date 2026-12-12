import { Form } from '@inertiajs/react';
import type { ComponentProps, ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useHydrated } from '@/lib/use-hydrated';

export function AccountForm<T extends object = Record<string, string>>(
    props: Omit<ComponentProps<typeof Form<T>>, 'method' | 'noValidate'>,
) {
    return <Form<T> {...props} method="post" noValidate />;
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
    return <Input autoComplete="username" {...props} type="text" inputMode="email" name="email" />;
}

export function AccountAlert({ children, ...props }: ComponentProps<'p'>) {
    return (
        <p {...props} role="alert" className={`text-destructive ${props.className ?? ''}`}>
            {children}
        </p>
    );
}

export function NewAccountPassword({
    error,
    value,
    onChange,
}: { error?: string } & Pick<ComponentProps<typeof Input>, 'value' | 'onChange'>) {
    return (
        <label htmlFor="new-account-password" className="grid gap-1">
            New password
            <Input
                id="new-account-password"
                name="password"
                type="password"
                autoComplete="new-password"
                value={value}
                onChange={onChange}
                required
                aria-invalid={!!error}
                aria-describedby={error ? 'new-account-password-error' : undefined}
            />
            {error && <AccountAlert id="new-account-password-error">{error}</AccountAlert>}
        </label>
    );
}

export function AccountStatus({ children }: { children: ReactNode }) {
    return (
        <p role="status" className="text-sm">
            {children}
        </p>
    );
}
