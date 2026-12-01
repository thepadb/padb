// A Contributor's username, as onboarding and settings ask for it. See ADR 0013
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';

/** The `username` field, its error from the form's `errors`; `description` says where it shows. */
export function UsernameField({ defaultValue, description }: { defaultValue?: string; description: string }) {
    return (
        <Field name="username">
            <FieldLabel>Username</FieldLabel>
            <Input
                type="text"
                autoComplete="username"
                autoCapitalize="none"
                spellCheck={false}
                defaultValue={defaultValue}
            />
            <FieldDescription>3 to 30 letters, numbers, _ and -. {description}</FieldDescription>
            <FieldError />
        </Field>
    );
}
