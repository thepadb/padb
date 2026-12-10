import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ParkCountryField, ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs } from '@/components/sheet';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index, store } from '@/generated/routes/parks';

export default function ParkNew() {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" href={index.url()} className={cn(textLink, touchTarget)}>
                        Parks
                    </Link>,
                    'New Park',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Park</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New Park">
                <ParkNameField initial={draftText(data, 'name')} />
                <ParkCountryField initial={draftText(data, 'country')} />
            </ParkForm>
        </>
    );
}
