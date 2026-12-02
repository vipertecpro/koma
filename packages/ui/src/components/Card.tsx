import type { ComponentPropsWithoutRef, ElementType, ReactNode } from 'react';

type CardProps<T extends ElementType> = {
    as?: T;
    title?: ReactNode;
    actions?: ReactNode;
    inset?: boolean;
    padded?: boolean;
    className?: string;
    children?: ReactNode;
} & Omit<ComponentPropsWithoutRef<T>, 'as' | 'className' | 'children' | 'title'>;

/**
 * Koma's surface: one step up from the page with a hairline edge. A title or actions add a
 * header row; `padded={false}` lets a table or list run edge to edge.
 */
export function Card<T extends ElementType = 'section'>({
    as,
    title,
    actions,
    inset = false,
    padded = true,
    className = '',
    children,
    ...rest
}: CardProps<T>) {
    const Tag: ElementType = as ?? 'section';
    const classes = ['k-card', inset && 'k-card--inset', className].filter(Boolean).join(' ');

    return (
        <Tag className={classes} {...rest}>
            {title || actions ? (
                <header className="k-card__header">
                    {title ? <h2 className="k-card__title">{title}</h2> : <span />}
                    {actions}
                </header>
            ) : null}
            {padded ? <div className="k-card__body">{children}</div> : children}
        </Tag>
    );
}

/** What an empty list says instead of nothing: what's missing, and what to do about it. */
export function EmptyState({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
    return (
        <div className="k-empty">
            <strong>{title}</strong>
            {children ? <p style={{ margin: 0, maxWidth: 420 }}>{children}</p> : null}
            {action ? <div style={{ marginTop: 8 }}>{action}</div> : null}
        </div>
    );
}
