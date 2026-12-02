import type { CSSProperties } from 'react';

/** A reel scrubber drawn like an animator's timesheet: one cell per frame, the current one inked. */
export function Timesheet({ frames = 12, current }: { frames?: number; current: number }) {
    return (
        <div className="k-timesheet" style={{ '--k-frames': frames } as CSSProperties} aria-hidden="true">
            {Array.from({ length: frames }, (_, index) => (
                <i key={index} data-on={index === current}>
                    {index + 1}
                </i>
            ))}
        </div>
    );
}
