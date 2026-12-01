// The email and password form sign-up and sign-in share. See docs/agents/design.md
import { Form } from '@base-ui/react/form';
import type * as React from 'react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { useHydrated } from '@/lib/use-hydrated';

type Errors = Partial<Record<'email' | 'password', string>>;

/**
 * Email and password, checked here for what the browser can tell, then sent with `submit`, which gives an error to
 * show above the button, or nothing once it has moved on.
 */
export function AccountForm({
    action,
    newPassword,
    submit,
}: {
    /** The form's name and its button's, e.g. "Sign in" */
    action: string;
    /** Choosing a password rather than entering one */
    newPassword?: boolean;
    submit: (email: string, password: string) => Promise<string | undefined>;
}) {
    const hydrated = useHydrated();
    const [errors, setErrors] = useState<Errors>({});
    const [failure, setFailure] = useState('');
    const [busy, setBusy] = useState(false);
    return (
        <Form
            aria-label={action}
            errors={errors}
            noValidate
            className="mt-6 grid max-w-sm gap-5"
            onFormSubmit={async (values: Record<string, unknown>) => {
                const email = String(values.email ?? '').trim();
                const password = String(values.password ?? '');
                const found: Errors = {};
                if (!/^\S+@\S+\.\S+$/.test(email)) found.email = 'Enter an email address, like name@example.com.';
                if (newPassword ? password.length < 8 : password === '') {
                    found.password = newPassword ? 'Use at least 8 characters.' : 'Enter your password.';
                }
                setErrors(found);
                setFailure('');
                if (Object.keys(found).length > 0) return;
                setBusy(true);
                setFailure((await submit(email, password)) ?? '');
                setBusy(false);
            }}
        >
            <Field name="email">
                <FieldLabel>Email</FieldLabel>
                {/* Text, so our message shows when it's wrong rather than the browser's */}
                <Input type="text" inputMode="email" autoComplete="email" spellCheck={false} />
                <FieldError />
            </Field>
            <Field name="password">
                <FieldLabel>Password</FieldLabel>
                <Input type="password" autoComplete={newPassword ? 'new-password' : 'current-password'} />
                {newPassword && <FieldDescription>At least 8 characters.</FieldDescription>}
                <FieldError />
            </Field>
            <p role="alert" className="text-sm font-medium text-destructive empty:hidden">
                {failure}
            </p>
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
