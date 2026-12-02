import inertia from '@inertiajs/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { woff2Only } from '@koma/ui/vite';
import { defineConfig } from 'vite';
import { nativephpHotFile, nativephpMobile } from './vendor/nativephp/mobile/resources/js/vite-plugin.js';

export default defineConfig({
    plugins: [
        laravel({
            input: 'resources/js/app.tsx',
            refresh: true,
            // Herd serves the app over HTTPS, so `npm run dev` uses Herd's certificate for it
            // too. Run `herd secure koma-mobile` once before the first `npm run dev`.
            detectTls: 'koma-mobile.test',
            // `--mode=ios` / `--mode=android` builds write their own hot file, so a device
            // dev server never collides with the browser one.
            hotFile: nativephpHotFile(),
        }),
        inertia(),
        react(),
        woff2Only(),
        // On device builds this points the app at the on-device PHP runtime, and on iOS
        // routes axios through it. It also checks that axios is a dependency.
        nativephpMobile(),
    ],
    server: {
        watch: {
            ignored: ['**/storage/framework/views/**'],
        },
    },
});
