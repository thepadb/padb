// The contributor terms, whose version onboarding accepts. Changing these words makes a new version (src/lib/terms.ts).
// See ADR 0013
import { createFileRoute } from '@tanstack/react-router';
import { cn } from 'cn';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { termsVersion } from '@/lib/terms';

export const Route = createFileRoute('/terms')({
    head: () => ({ meta: [{ title: 'Contributor terms - Parks & Attractions Database' }] }),
    component: TermsPage,
});

function TermsPage() {
    return (
        <>
            <h1 className={pageHeading}>Contributor terms</h1>
            <p className={cn(quietNote, 'mt-2')}>
                Version <span className="tabular-nums">{termsVersion}</span>
            </p>
            <div className="mt-6 grid max-w-prose gap-4">
                <p>To edit the Parks & Attractions Database (PADB), you agree that:</p>
                <ol className="grid list-decimal gap-3 pl-6">
                    <li>
                        <strong>Your username is public.</strong> It's shown beside every edit you make, on this site,
                        in the API and in the data anyone can download. Your email address never is.
                    </li>
                    <li>
                        <strong>What you add is open data.</strong> You license your edits to PADB under the Open
                        Database License 1.0, so anyone may use, share and build on them, crediting PADB.
                    </li>
                    <li>
                        <strong>You add only what you may share.</strong> Add facts you know or can check. Don't copy
                        from other databases, sites or books unless their licence allows it under the Open Database
                        License.
                    </li>
                    <li>
                        <strong>You edit in good faith.</strong> Keep to the facts and keep them accurate. A new
                        Contributor's edits wait for review, Moderators can reject any edit, and accounts that harm the
                        database can be banned.
                    </li>
                </ol>
                <p>
                    <a className={cn(textLink, touchTarget)} href="https://opendatacommons.org/licenses/odbl/1-0/">
                        Read the Open Database License 1.0
                    </a>
                </p>
                <p>When these terms change, we'll ask you to accept the new version before you edit again.</p>
            </div>
        </>
    );
}
