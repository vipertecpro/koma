/** The few line icons Koma uses, drawn inline so there's no icon library. */
const paths = {
    home: 'M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z',
    profile: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm-8 9a8 8 0 0 1 16 0',
    settings:
        'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zm8-3l2-1-2-4-2 .5-1.5-1-.5-2.5h-4l-.5 2.5-1.5 1-2-.5-2 4 2 1v2l-2 1 2 4 2-.5 1.5 1 .5 2.5h4l.5-2.5 1.5-1 2 .5 2-4-2-1z',
    desk: 'M3 5h18v4H3zM5 9v10h14V9M9 13h6',
    series: 'M4 4h7v16H4zM13 4h7v7h-7zM13 13h7v7h-7z',
    logout: 'M15 4h4v16h-4M10 8l-4 4 4 4M6 12h11',
    search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zm10 3l-5-5',
} as const;

export type IconName = keyof typeof paths;

export default function Icon({ name, size = 22 }: { name: IconName; size?: number }) {
    return (
        <svg
            viewBox="0 0 24 24"
            width={size}
            height={size}
            fill="none"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <path d={paths[name]} />
        </svg>
    );
}
