import { cn } from 'cn';
import { RevisionList } from '@/components/revision-list';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { revisions as contributorRevisions } from '@/generated/routes/api/contributors';
import type { ContributorShowProps } from '@/generated/types';
import { joinedOn, roleTitle } from '@/lib/contributors';

export default function Show({ contributor, revisions }: ContributorShowProps) {
    const { username, role, created_at } = contributor;
    const title = roleTitle(role);
    return (
        <>
            <h1 className={cn(pageHeading, 'break-words')}>{username}</h1>
            <p className={cn(quietNote, 'mt-1 mb-8')}>
                {title && <span className="font-medium text-foreground">{title}. </span>}
                <time dateTime={created_at}>{joinedOn(created_at)}</time>
            </p>
            <Section title="Revisions">
                <RevisionList
                    key={username}
                    page={revisions}
                    endpoint={contributorRevisions.url({ username })}
                    leading="record"
                />
            </Section>
        </>
    );
}
