import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { Shell } from '@/components/shell';

void createInertiaApp({
    serverHead: true,
    layout: () => Shell,
});

if (import.meta.env.DEV) {
    document.addEventListener('laravel:restarted', event => {
        event.preventDefault();
        router.reload();
    });
}
