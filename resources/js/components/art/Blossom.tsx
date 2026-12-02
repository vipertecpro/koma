import { ink, paper, useTone } from './Screentone';

/** A cherry branch over a hill, the kind of thing fans draw for a spring arc. */
export function Blossom({ className = '' }: { className?: string }) {
    const tone = useTone();

    return (
        <svg viewBox="0 0 400 320" preserveAspectRatio="xMidYMid slice" className={className} aria-hidden="true">
            {tone.defs}
            <rect width="400" height="320" style={paper} />
            <rect width="400" height="320" fill={`url(#${tone.light})`} />
            <path
                d="M0 250 C90 220 160 260 240 240 C310 222 360 236 400 230 V320 H0Z"
                style={{ ...paper, ...ink }}
                strokeWidth="3"
            />
            <path
                d="M70 250 C80 180 120 130 170 100 M120 160 C150 150 170 160 190 150 M150 118 C180 90 220 84 250 70"
                style={ink}
                strokeWidth="6"
                fill="none"
                strokeLinecap="round"
            />
            <g style={{ fill: 'var(--k-spot)', ...ink }} strokeWidth="2.5">
                <circle cx="190" cy="150" r="14" />
                <circle cx="250" cy="70" r="16" />
                <circle cx="214" cy="92" r="12" />
                <circle cx="170" cy="100" r="13" />
                <circle cx="290" cy="110" r="10" />
                <circle cx="320" cy="60" r="9" />
            </g>
            <path d="M300 170 l10 14 M330 140 l8 12 M270 200 l9 12" style={ink} strokeWidth="2.5" />
            <circle cx="330" cy="250" r="26" style={{ fill: 'var(--k-marker)', ...ink }} strokeWidth="3" />
        </svg>
    );
}
