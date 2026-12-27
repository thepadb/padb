import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ApiKeyBlocks } from '@/components/api-key-blocks';
import { BanControls } from '@/components/ban-controls';
import { ReviewStandingControls } from '@/components/review-standing-controls';
import { RevisionList } from '@/components/revision-list';
import { RoleControls } from '@/components/role-controls';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { api_keys as searchApiKeys } from '@/generated/routes/moderation';
import { contributor_revisions as contributorRevisions } from '@/generated/routes/web_reads';
import type { ContributorShowProps } from '@/generated/types';
import { joinedOn, roleTitle } from '@/lib/contributors';

export default function Show({ contributor, revisions, moderation }: ContributorShowProps) {
    const { username, role, created_at } = contributor;
    const title = roleTitle(role);
    return (
        <>
            <h1 className={cn(pageHeading, 'break-words')}>{username}</h1>
            <p className={cn(quietNote, 'mt-1 mb-8')}>
                {title && <span className="font-medium text-foreground">{title}. </span>}
                <time dateTime={created_at}>{joinedOn(created_at)}</time>
            </p>
            {/* Only for Moderators and Admins. See ADR 0013 */}
            {moderation && (
                <Section title="Moderation">
                    <div className="grid gap-6">
                        <BanControls username={username} moderation={moderation} />
                        <div className="grid justify-items-start gap-3">
                            {moderation.api_keys.length ? (
                                <ApiKeyBlocks
                                    key={username}
                                    label={`${username}’s API keys`}
                                    items={moderation.api_keys.map(key => ({
                                        username,
                                        canBlock: moderation.can_ban,
                                        key,
                                    }))}
                                />
                            ) : (
                                <p className="text-sm">No API keys.</p>
                            )}
                            <Link className={`${textLink} ${touchTarget} text-sm`} href={searchApiKeys.url()}>
                                Find an API key by its prefix
                            </Link>
                        </div>
                        <RoleControls username={username} role={role} moderation={moderation} />
                        <ReviewStandingControls
                            username={username}
                            inReview={moderation.in_review}
                            changes={moderation.can_change_standing}
                        />
                    </div>
                </Section>
            )}
            <Section title="Revisions">
                <RevisionList
                    key={username}
                    page={revisions}
                    endpoint={after => contributorRevisions.url({ username }, { query: { after } })}
                    leading="record"
                />
            </Section>
        </>
    );
}
