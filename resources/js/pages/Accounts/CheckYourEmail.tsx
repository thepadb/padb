import { Head, Link } from '@inertiajs/react';
import { pageHeading, textLink, touchTarget } from '@/components/text';

export default function CheckYourEmail() {
    return (
        <>
            <Head title="Check your email" />
            <h1 className={pageHeading}>Check your email</h1>
            <p className="mt-2 text-muted-foreground">If an email is on its way, it will arrive shortly.</p>
            <Link href="/sign-in" className={`${textLink} ${touchTarget} mt-5`}>
                Back to sign in
            </Link>
        </>
    );
}
