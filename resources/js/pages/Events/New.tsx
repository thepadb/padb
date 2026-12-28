import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { SeasonField } from '@/components/event-editors';
import { ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs } from '@/components/sheet';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { Field, FieldError } from '@/components/ui/field';
import { store } from '@/generated/routes/events';
import type { EventNewProps } from '@/generated/types';
import { parkUrl } from '@/lib/park';

export default function EventNew({ park }: EventNewProps) {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="park" href={parkUrl(park)} className={cn(textLink, touchTarget)}>
                        {park.name}
                    </Link>,
                    'New Event',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Event at {park.name}</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New Event">
                <input type="hidden" name="park" value={park.id} />
                <Field name="park">
                    <FieldError />
                </Field>
                <ParkNameField initial={draftText(data, 'name')} />
                <SeasonField initial={draftText(data, 'season')} />
            </ParkForm>
        </>
    );
}
