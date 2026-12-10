import { Link } from '@inertiajs/react';
import { ParkCountryField, ParkForm, ParkNameField } from '@/components/park-editors';
import { Breadcrumbs } from '@/components/sheet';
import { pageHeading, textLink } from '@/components/text';
import { index, store } from '@/generated/routes/parks';

export default function ParkNew() {
    return (
        <>
            <Breadcrumbs>
                {[
                    <Link key="parks" href={index.url()} className={textLink}>
                        Parks
                    </Link>,
                    'New Park',
                ]}
            </Breadcrumbs>
            <h1 className={`my-5 ${pageHeading}`}>New Park</h1>
            <ParkForm action={store.url()} label="New Park">
                <ParkNameField />
                <ParkCountryField />
            </ParkForm>
        </>
    );
}
