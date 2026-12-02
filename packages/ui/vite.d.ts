import type { Plugin } from 'vite';

/** Drops Fontsource's woff fallbacks so builds ship woff2 only. */
export function woff2Only(): Plugin;
