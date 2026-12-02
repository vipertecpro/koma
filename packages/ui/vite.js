/**
 * Fontsource's CSS lists a woff fallback after every woff2 file. Every browser Koma supports,
 * and both mobile web views, read woff2, so the fallbacks only double the build: about 850
 * extra files for the Japanese subsets. This drops them before Vite collects the font files.
 *
 * Two hooks, because CSS reaches Vite two ways: Tailwind inlines `@import`s itself and hands
 * Vite the result (the transform hook sees it), while plain Vite inlines them inside its own
 * PostCSS run (only a PostCSS plugin sees that).
 *
 * Plain JavaScript on purpose: the NativePHP app's Vite config loads it straight from
 * node_modules, where Node won't strip TypeScript.
 *
 * @returns {import('vite').Plugin}
 */
export function woff2Only() {
    return {
        name: 'koma:woff2-only',
        enforce: 'pre',
        config() {
            return { css: { postcss: { plugins: [dropWoffDeclarations()] } } };
        },
        transform(code, id) {
            if (!id.split('?')[0].endsWith('.css') || !code.includes('.woff)')) {
                return null;
            }

            return { code: withoutWoff(code), map: null };
        },
    };
}

const WOFF_FALLBACK = /,\s*url\([^)]*\.woff\)\s*format\(["']woff["']\)/g;

function withoutWoff(css) {
    return css.replace(WOFF_FALLBACK, '');
}

function dropWoffDeclarations() {
    return {
        postcssPlugin: 'koma-woff2-only',
        Declaration: {
            src(declaration) {
                declaration.value = withoutWoff(declaration.value);
            },
        },
    };
}
