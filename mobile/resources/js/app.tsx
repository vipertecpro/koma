import '@koma/ui/tokens.css';
import '@koma/ui/fonts.css';
import '@koma/ui/components.css';
import '../css/app.css';

import { axiosAdapter } from '@inertiajs/core';
import { createInertiaApp } from '@inertiajs/react';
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
