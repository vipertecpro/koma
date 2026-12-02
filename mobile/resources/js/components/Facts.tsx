import { Icon } from '@koma/ui';

/** One entry in a `.k-facts` sheet; nothing at all when there is no value. */
export function Fact({
    label,
    value,
    wide = false,
}: {
    label: string;
    value: string | null | undefined;
    wide?: boolean;
}) {
    if (!value) {
        return null;
    }

    return (
        <div className={wide ? 'fact--wide' : undefined}>
            <dt>{label}</dt>
            <dd>{value}</dd>
        </div>
    );
}

/** A link out to a source, as a row with an external-link icon. It opens outside the app. */
export function ExternalLink({ href, label }: { href: string; label: string }) {
    return (
        <a href={href} target="_blank" rel="noopener noreferrer" className="outlink">
            {label}
            <Icon name="external" size={16} />
        </a>
    );
}

/** The CC BY-SA credit under text taken from Wikipedia. */
export function WikipediaCredit({ href }: { href: string }) {
    return (
        <p className="credit">
            From{' '}
            <a href={href} target="_blank" rel="noopener noreferrer">
                Wikipedia
            </a>
            , under CC BY-SA 4.0.
        </p>
    );
}
