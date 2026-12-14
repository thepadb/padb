import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';
import { fileURLToPath } from 'node:url';

export default defineConfig(({ isSsrBuild }) => ({
    plugins: lazyPlugins(() => [
        process.env.VITEST !== 'true'
            && laravel({
                input: 'resources/js/app.tsx',
                ssr: 'resources/js/ssr.tsx',
                refresh: ['resources/views/**'],
                detectTls: false,
            }),
        inertia(),
        react(),
        tailwindcss(),
    ]),
    resolve: { alias: { '@': fileURLToPath(new URL('./resources/js', import.meta.url)) } },
    // See ADR 0026.
    ssr: isSsrBuild ? { noExternal: true } : {},
    build: isSsrBuild ? { rolldownOptions: { output: { entryFileNames: 'app.js', codeSplitting: false } } } : {},
    server: { host: 'localhost', watch: { ignored: ['**/storage/**', '**/target/**'] } },
    test: { include: ['resources/js/**/*.test.ts'] },
}));
