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
        <div className={wide ? 'col-span-full' : undefined}>
            <dt>{label}</dt>
            <dd>{value}</dd>
        </div>
    );
}

/** A link out to a source, shown as a row with an external-link icon. */
export function ExternalLink({ href, label }: { href: string; label: string }) {
    return (
        <a
            href={href}
            rel="noreferrer"
            className="flex items-center justify-between rounded-md border border-line px-3 py-2 text-sm text-muted no-underline hover:border-line-strong hover:text-fg"
        >
            {label}
            <Icon name="external" size={15} />
        </a>
    );
}
