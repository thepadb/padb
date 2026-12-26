import { SimplePlacedNew } from '@/components/simple-placed-new';
import { store } from '@/generated/routes/meet_and_greets';
import type { MeetAndGreetNewProps } from '@/generated/types';

export default function MeetAndGreetNew(props: MeetAndGreetNewProps) {
    return <SimplePlacedNew {...props} action={store.url()} label="Meet & Greet" />;
}
