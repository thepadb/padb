import { createInertiaApp } from '@inertiajs/react';
import { Shell } from '@/components/shell';

createInertiaApp({
    serverHead: true,
    layout: () => Shell,
});
