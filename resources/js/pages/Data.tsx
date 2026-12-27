import { cn } from 'cn';
import { pageHeading, quietNote, sectionHeading, textLink, touchTarget } from '@/components/text';
import { index as changes } from '@/generated/routes/api/changes';
import type { DataProps } from '@/generated/types';

const madeAt = new Intl.DateTimeFormat('en-GB', {
    dateStyle: 'long',
    timeStyle: 'short',
    timeZone: 'UTC',
});
const byteCount = new Intl.NumberFormat('en-GB', { style: 'unit', unit: 'byte', unitDisplay: 'long' });

export default function Data({ dump, attribution }: DataProps) {
    const start = changes.url({ query: { after: dump?.cursor } });

    return (
        <div className="max-w-prose space-y-6">
            <div>
                <h1 className={pageHeading}>Data</h1>
                <p className="mt-2 text-muted-foreground">Download a snapshot of PADB’s public data for reuse.</p>
            </div>
            <section aria-labelledby="latest-dump" className="space-y-2">
                <h2 id="latest-dump" className={sectionHeading}>
                    Latest Dump
                </h2>
                {dump ? (
                    <>
                        <p className={quietNote}>
                            Made on{' '}
                            <time dateTime={dump.created_at}>{madeAt.format(new Date(dump.created_at))} UTC</time>
                        </p>
                        <ul className="divide-y rounded-md border">
                            {dump.files.map(file => (
                                <li
                                    key={file.url}
                                    className="flex flex-wrap items-center justify-between gap-x-4 px-3 lg:py-2"
                                >
                                    <a href={file.url} className={cn(textLink, touchTarget, 'wrap-anywhere text-sm')}>
                                        {file.name}
                                    </a>
                                    <span className={quietNote}>{byteCount.format(file.size)}</span>
                                </li>
                            ))}
                        </ul>
                    </>
                ) : (
                    <p className={quietNote}>No Dump has been published yet.</p>
                )}
            </section>
            <section aria-labelledby="licence" className="space-y-2 text-sm">
                <h2 id="licence" className={sectionHeading}>
                    Licence and attribution
                </h2>
                <p>
                    You can share and adapt the data under the{' '}
                    <a href="https://opendatacommons.org/licenses/odbl/1-0/" className={textLink}>
                        Open Database License (ODbL) 1.0
                    </a>
                    . Credit PADB when you reuse the data, and share any adapted database you use publicly under the
                    same licence. You can use this attribution:
                </p>
                <blockquote className="border-s-2 ps-3 text-muted-foreground">{attribution}</blockquote>
            </section>
            <section aria-labelledby="change-feed" className="space-y-2 text-sm">
                <h2 id="change-feed" className={sectionHeading}>
                    Change Feed
                </h2>
                <p>
                    After loading a Dump, use the Change Feed to keep your copy up to date without downloading it again.
                </p>
                <ol className="list-decimal space-y-2 ps-5">
                    <li>
                        Request <code>/api/v1/changes</code> with the Dump’s cursor as <code>after</code>. If the Dump
                        has no cursor, omit <code>after</code> to start at the beginning.
                        {dump && <code className="mt-1 block wrap-anywhere text-muted-foreground">GET {start}</code>}
                    </li>
                    <li>
                        Apply the changes in order. Replace records with the public state in each entry, or remove them
                        when the entry marks them as removed.
                    </li>
                    <li>
                        Use the response’s <code>next</code> cursor as <code>after</code> in your next request. When
                        there are no changes, wait before polling again with the same cursor.
                    </li>
                </ol>
            </section>
        </div>
    );
}
