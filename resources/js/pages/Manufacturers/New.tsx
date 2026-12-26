import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ParkCountryField, ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index, store } from '@/generated/routes/manufacturers';

export default function ManufacturerNew() {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="manufacturers" href={index.url()} className={cn(textLink, touchTarget)}>
                        Manufacturers
                    </Link>,
                    'New Manufacturer',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Manufacturer</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New Manufacturer">
                <ParkNameField initial={draftText(data, 'name')} />
                <Section title="Details">
                    <ParkCountryField initial={draftText(data, 'country')} clearable />
                </Section>
            </ParkForm>
        </>
    );
}
