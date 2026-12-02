import { useId } from 'react';

/**
 * Original line art for Koma, drawn in SVG with the theme's ink and paper so it follows dark
 * mode. No characters from existing series appear anywhere in the project.
 */
export function useTone() {
    const id = useId().replace(/:/g, '');

    return {
        light: `tone-light-${id}`,
        dense: `tone-dense-${id}`,
        defs: (
            <defs>
                <pattern id={`tone-light-${id}`} width="6" height="6" patternUnits="userSpaceOnUse">
                    <circle cx="3" cy="3" r="1.2" style={{ fill: 'var(--k-ink)' }} opacity=".32" />
                </pattern>
                <pattern id={`tone-dense-${id}`} width="6" height="6" patternUnits="userSpaceOnUse">
                    <circle cx="3" cy="3" r="1.9" style={{ fill: 'var(--k-ink)' }} opacity=".5" />
                </pattern>
            </defs>
        ),
    };
}

export const ink = { stroke: 'var(--k-ink)' } as const;
export const paper = { fill: 'var(--k-sheet)' } as const;
export const solid = { fill: 'var(--k-ink)' } as const;
