import { Link } from '@inertiajs/react';
import { Icon } from '@koma/ui';
import type { CSSProperties, ReactNode } from 'react';

/**
 * A titled row that scrolls sideways, snapping to each item and running to the screen's edges.
 * `href` adds a "See all" link; `aside` puts a quiet note there instead.
 */
export default function Rail({
    title,
    href,
    action = 'See all',
    aside,
    item,
    children,
}: {
    title: ReactNode;
    href?: string;
    action?: string;
    aside?: ReactNode;
    /** The width of each item, such as "136px". */
    item?: string;
    children: ReactNode;
}) {
    const style = (item ? { '--k-rail-item': item } : undefined) as CSSProperties | undefined;

    return (
        <section className="rail">
            <div className="k-section-head">
                <h2>{title}</h2>
                {href ? (
                    <Link href={href} className="rail__more">
                        {action}
                        <Icon name="chevronRight" size={15} />
                    </Link>
                ) : aside ? (
                    <span className="rail__aside">{aside}</span>
                ) : null}
            </div>
            <div className="k-rail" style={style}>
                {children}
            </div>
        </section>
    );
}
