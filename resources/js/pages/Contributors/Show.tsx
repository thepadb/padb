import { cn } from 'cn';
import { BanControls } from '@/components/ban-controls';
import { ReviewStandingControls } from '@/components/review-standing-controls';
import { RevisionList } from '@/components/revision-list';
import { RoleControls } from '@/components/role-controls';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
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
