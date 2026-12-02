/** A small inked star next to verified names. */
export default function VerifiedBadge({ size = 16 }: { size?: number }) {
    return (
        <svg
            viewBox="0 0 24 24"
            width={size}
            height={size}
            role="img"
            aria-label="Verified"
            className="inline-block shrink-0"
        >
            <path
                d="M12 2l2.6 3.4 4.2-.6.6 4.2L22 12l-3.4 2.6.6 4.2-4.2.6L12 22l-2.6-3.4-4.2.6-.6-4.2L2 12l3.4-2.6-.6-4.2 4.2-.6z"
                style={{ fill: 'var(--k-spot)', stroke: 'var(--k-ink)' }}
                strokeWidth="1.5"
            />
            <path d="M8 12.5l2.6 2.5L16 9.5" fill="none" style={{ stroke: 'var(--k-spot-ink)' }} strokeWidth="2.2" />
        </svg>
    );
}
