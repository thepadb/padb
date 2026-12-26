import { SimplePlacedSheet } from '@/components/simple-placed-sheet';
import type { MeetAndGreetShowProps } from '@/generated/types';
import { meet_and_greetActions } from '@/lib/simple-placed';

export default function MeetAndGreetShow(props: MeetAndGreetShowProps) {
    return (
        <SimplePlacedSheet
            {...props}
            show={props.meet_and_greet}
            actions={meet_and_greetActions(props.meet_and_greet.id)}
        />
    );
}
