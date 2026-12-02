import { Link } from '@inertiajs/react';
import { Icon } from '@koma/ui';
import type { CSSProperties, ReactNode } from 'react';

/** A titled row that scrolls sideways, snapping to each item. */
export default function Rail({
    title,
    href,
    action = 'See all',
    item,
    className = '',
    children,
}: {
    title: ReactNode;
    href?: string;
    action?: string;
    item?: string;
    className?: string;
    children: ReactNode;
}) {
    const style = (item ? { '--k-rail-item': item } : undefined) as CSSProperties | undefined;

    return (
        <section className={['k-page', className].filter(Boolean).join(' ')}>
            <div className="k-section-head">
                <h2>{title}</h2>
                {href ? (
                    <Link href={href} className="inline-flex items-center gap-1">
                        {action}
                        <Icon name="chevronRight" size={15} />
                    </Link>
                ) : null}
            </div>
            <div className="k-rail pb-1" style={style}>
                {children}
            </div>
        </section>
    );
}
