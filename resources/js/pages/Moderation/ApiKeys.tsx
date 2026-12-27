import { Head, router } from '@inertiajs/react';
import { useState } from 'react';
import { ApiKeyBlocks } from '@/components/api-key-blocks';
import { ContributorLink } from '@/components/contributor-link';
import { pageHeading, quietNote, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { api_keys as searchApiKeys } from '@/generated/routes/moderation';
import type { ApiKeySearchProps } from '@/generated/types';
import { useHydrated } from '@/lib/use-hydrated';

export default function ApiKeys({ prefix, matches }: ApiKeySearchProps) {
    const [query, setQuery] = useState(prefix);
    const hydrated = useHydrated();
    return (
        <>
            <Head title="Find an API key" />
            <h1 className={`${pageHeading} mb-2`}>Find an API key</h1>
            <p className={`${quietNote} mb-6`}>To block or unblock a key that has been reported.</p>
            <search>
                <form
                    action={searchApiKeys.url()}
                    className="mb-8 grid max-w-sm gap-4"
                    onSubmit={event => {
                        event.preventDefault();
                        router.get(searchApiKeys.url(), { prefix: query.trim() }, { preserveState: true });
                    }}
                >
                    <Field name="prefix">
                        <FieldLabel>Key prefix</FieldLabel>
                        <Input
                            name="prefix"
                            value={query}
                            // A pasted key is cut to its prefix, so the key itself never goes into the URL
                            onChange={event => setQuery(event.target.value.trim().slice(0, 12))}
                            autoComplete="off"
                            spellCheck={false}
                            className="font-mono"
                        />
                        <FieldDescription>The first 12 characters of the key, starting padb_.</FieldDescription>
                    </Field>
                    {/* Only once hydrated: sent before then, a whole pasted key would go into the URL */}
                    <Button type="submit" className="justify-self-start" disabled={!hydrated}>
                        Find key
                    </Button>
                </form>
            </search>
            <p role="status" className={quietNote}>
                {prefix && (matches.length ? '' : `No API key has the prefix ${prefix}.`)}
            </p>
            {matches.length > 0 && (
                <ApiKeyBlocks
                    key={prefix}
                    label="Matching API keys"
                    items={matches.map(({ username, can_block: canBlock, key }) => ({
                        username,
                        canBlock,
                        key,
                        owner: (
                            <p className="text-sm">
                                <ContributorLink username={username} className={touchTarget} />
                            </p>
                        ),
                    }))}
                />
            )}
        </>
    );
}
