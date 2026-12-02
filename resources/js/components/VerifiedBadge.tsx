/** A small seal next to verified names. */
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
                d="M12 2.5l2.4 1.9 3-.3.9 2.9 2.6 1.6-.8 2.9.8 2.9-2.6 1.6-.9 2.9-3-.3L12 21.5l-2.4-1.9-3 .3-.9-2.9-2.6-1.6.8-2.9-.8-2.9 2.6-1.6.9-2.9 3 .3z"
                style={{ fill: 'var(--k-accent-fill)' }}
            />
            <path
                d="M8.3 12.3l2.5 2.4 4.9-5"
                fill="none"
                stroke="#fff"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
            />
        </svg>
    );
}
