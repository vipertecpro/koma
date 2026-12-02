import '@koma/ui/tokens.css';
import '@koma/ui/fonts.css';
import '@koma/ui/components.css';
import '../css/app.css';

import { axiosAdapter } from '@inertiajs/core';
import { createInertiaApp, router } from '@inertiajs/react';
import axios from 'axios';

void createInertiaApp({
    title: (title) => (title ? `${title} · Koma` : 'Koma'),
    // Inertia 3 has its own HTTP client. On iOS, NativePHP's Vite plugin hands axios a
    // transport that reaches the PHP runtime inside the app, so Inertia must use axios.
    http: axiosAdapter(axios),
    progress: {
        color: 'var(--k-accent)',
    },
});

// Back from the background after the lock's ten minutes: ask the server for this screen again, so
// the app lock (if it's on) asks before anything is shown.
const IDLE_MS = 10 * 60 * 1000;
let hiddenAt = 0;
document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
        hiddenAt = Date.now();
    } else if (hiddenAt > 0 && Date.now() - hiddenAt > IDLE_MS) {
        hiddenAt = 0;
        router.reload();
    }
});
