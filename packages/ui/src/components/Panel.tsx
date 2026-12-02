import type { ComponentPropsWithoutRef, ElementType, ReactNode } from 'react';

type Tone = 'none' | 'light' | 'normal' | 'dense';

type PanelProps<T extends ElementType> = {
    as?: T;
    caption?: ReactNode;
    splash?: boolean;
    tone?: Tone;
    className?: string;
    children?: ReactNode;
} & Omit<ComponentPropsWithoutRef<T>, 'as' | 'className' | 'children'>;

const toneClass: Record<Tone, string> = {
    none: '',
    light: 'k-tone-light',
    normal: 'k-tone',
    dense: 'k-tone-dense',
};

/** A koma: Koma's basic surface. Ink border, no radius, no shadow; shading only through screentone. */
export function Panel<T extends ElementType = 'div'>({
    as,
    caption,
    splash = false,
    tone = 'none',
    className = '',
    children,
    ...rest
}: PanelProps<T>) {
    const Tag: ElementType = as ?? 'div';
    const classes = ['k-panel', splash && 'k-panel--splash', toneClass[tone], className].filter(Boolean).join(' ');

    return (
        <Tag className={classes} {...rest}>
            {caption ? <span className="k-caption">{caption}</span> : null}
            {children}
        </Tag>
    );
}
