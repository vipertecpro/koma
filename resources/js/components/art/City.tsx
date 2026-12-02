import { ink, paper, solid, useTone } from './Screentone';

/** A night skyline in ink and screentone. */
export function City({ className = '' }: { className?: string }) {
    const tone = useTone();

    return (
        <svg viewBox="0 0 600 260" preserveAspectRatio="xMidYMid slice" className={className} aria-hidden="true">
            {tone.defs}
            <rect width="600" height="260" style={paper} />
            <rect width="600" height="150" fill={`url(#${tone.light})`} />
            <circle cx="470" cy="70" r="36" style={{ ...paper, ...ink }} strokeWidth="3" />
            <g style={{ ...paper, ...ink }} strokeWidth="3">
                <rect x="20" y="120" width="70" height="150" />
                <rect x="100" y="80" width="80" height="190" />
                <rect x="190" y="140" width="60" height="130" />
                <rect x="262" y="60" width="96" height="210" />
                <rect x="370" y="130" width="70" height="140" />
                <rect x="452" y="100" width="64" height="170" />
                <rect x="528" y="150" width="60" height="120" />
            </g>
            <g style={solid}>
                <rect x="116" y="100" width="12" height="14" />
                <rect x="146" y="130" width="12" height="14" />
                <rect x="280" y="84" width="12" height="14" />
                <rect x="314" y="120" width="12" height="14" />
                <rect x="40" y="150" width="12" height="14" />
                <rect x="468" y="124" width="12" height="14" />
                <rect x="390" y="160" width="12" height="14" />
            </g>
            <rect x="262" y="60" width="96" height="210" fill={`url(#${tone.dense})`} />
            <path d="M0 252 H600" style={ink} strokeWidth="4" />
        </svg>
    );
}
