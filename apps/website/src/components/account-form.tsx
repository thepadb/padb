// The account pages' form: an email, a password, or both. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type * as React from 'react';
import { useState } from 'react';
import { cn } from 'cn';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useHydrated } from '@/lib/use-hydrated';

type Errors = Partial<Record<'email' | 'currentPassword' | 'password', string>>;

/** What the form asked for, each `''` if it didn't ask. */
export type AccountValues = { email: string; currentPassword: string; password: string };

/** A failure on an account page, e.g. a wrong password, announced as it appears; hidden while empty. */
export function AccountAlert({ className, children }: { className?: string; children: React.ReactNode }) {
    return (
        <p role="alert" className={cn('text-sm font-medium text-destructive empty:hidden', className)}>
            {children}
        </p>
    );
}

/** A confirmation on an account page, e.g. a changed password, announced politely as it appears; hidden while empty. */
export function AccountStatus({ className, children }: { className?: string; children: React.ReactNode }) {
    return (
        <p role="status" className={cn('text-sm empty:hidden', className)}>
            {children}
        </p>
    );
}

/**
 * An email, a password, or both, checked here for what the browser can tell, then sent with `submit`, which gives an
 * error to show above the button, or nothing once it has moved on.
 */
export function AccountForm({
    action,
    email: askEmail = true,
    password: askPassword,
    passwordLabel = 'Password',
    submit,
}: {
    /** The form's name and its button's, e.g. "Sign in" */
    action: string;
    /** Whether it asks for an email; it does unless `false` */
    email?: boolean;
    /**
     * Whether it asks for a password, and whether one entered (`current`), chosen (`new`), or both, the current one
     * first (`change`); none if left out
     */
    password?: 'current' | 'new' | 'change';
    /** The password field's label, e.g. "New password" */
    passwordLabel?: string;
    submit: (values: AccountValues) => Promise<string | undefined>;
}) {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [failure, setFailure] = useState('');
    const [busy, setBusy] = useState(false);
    const askCurrent = askPassword === 'change';
    const newPassword = askPassword === 'new' || askCurrent;
    return (
        <Form
            aria-label={action}
            errors={errors}
            noValidate
            className="mt-6 grid max-w-sm gap-5"
            onFormSubmit={async (values: Record<string, unknown>) => {
                const email = String(values.email ?? '').trim();
                const password = String(values.password ?? '');
                const currentPassword = String(values.currentPassword ?? '');
                const found: Errors = {};
                if (askEmail && !/^\S+@\S+\.\S+$/.test(email))
                    found.email = 'Enter an email address, like name@example.com.';
                if (askCurrent && currentPassword === '') found.currentPassword = 'Enter your current password.';
                if (askPassword && (newPassword ? password.length < 8 : password === '')) {
                    found.password = newPassword ? 'Use at least 8 characters.' : 'Enter your password.';
                }
                setErrors(found);
                setFailure('');
                if (Object.keys(found).length > 0) return;
                setBusy(true);
                setFailure((await submit({ email, currentPassword, password })) ?? '');
                setBusy(false);
            }}
        >
            {askEmail && (
                <Field name="email">
                    <FieldLabel>Email</FieldLabel>
                    {/* Text, so our message shows when it's wrong rather than the browser's */}
                    <Input type="text" inputMode="email" autoComplete="email" spellCheck={false} />
                    <FieldError />
                </Field>
            )}
            {askCurrent && (
                <Field name="currentPassword">
                    <FieldLabel>Current password</FieldLabel>
                    <Input type="password" autoComplete="current-password" />
                    <FieldError />
                </Field>
            )}
            {askPassword && (
                <Field name="password">
                    <FieldLabel>{passwordLabel}</FieldLabel>
                    <Input type="password" autoComplete={newPassword ? 'new-password' : 'current-password'} />
                    {newPassword && <FieldDescription>At least 8 characters.</FieldDescription>}
                    <FieldError />
                </Field>
            )}
            <AccountAlert>{failure}</AccountAlert>
            {/* Only once hydrated: pressed before then, it would do nothing */}
            <div>{hydrated && <SubmitButton busy={busy}>{action}</SubmitButton>}</div>
        </Form>
    );
}

function SubmitButton({ busy, children }: { busy: boolean; children: React.ReactNode }) {
    return (
        // Focusable while it sends, so focus isn't dropped
        <Button type="submit" disabled={busy} focusableWhenDisabled>
            {children}
        </Button>
    );
}
