import { Link } from '@inertiajs/react';
import { cn } from 'cn';
import { ParkCountryField, ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs, Section } from '@/components/sheet';
import { draftText, useTermsDraft } from '@/components/terms-gate';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { index, store } from '@/generated/routes/operators';

export default function OperatorNew() {
    const action = store.url();
    const { data } = useTermsDraft(action);
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="operators" href={index.url()} className={cn(textLink, touchTarget)}>
                        Operators
                    </Link>,
                    'New Operator',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Operator</h1>
            <ParkForm key={data ? 'restored' : 'new'} action={action} label="New Operator">
                <ParkNameField initial={draftText(data, 'name')} />
                <Section title="Details">
                    <ParkCountryField initial={draftText(data, 'country')} clearable />
                </Section>
            </ParkForm>
        </>
    );
}
