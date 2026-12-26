import { SimplePlacedRemoved } from '@/components/simple-placed-removed';
import type { MeetAndGreetRemovedProps } from '@/generated/types';
import { meet_and_greetActions } from '@/lib/simple-placed';

export default function MeetAndGreetRemoved(props: MeetAndGreetRemovedProps) {
    return <SimplePlacedRemoved {...props} actions={meet_and_greetActions(props.id)} />;
}
