/** A thin progress bar with its numbers for screen readers. */
export function Progress({ value, max, label }: { value: number; max: number; label: string }) {
    const percent = max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0;

    return (
        <div
            className="k-progress"
            role="progressbar"
            aria-label={label}
            aria-valuemin={0}
            aria-valuemax={max}
            aria-valuenow={value}
        >
            <span style={{ width: `${percent}%` }} />
        </div>
    );
}

/**
 * One segment per episode: seen ones in the accent, ones the spoiler window already covers in a
 * tint of it. Long series fold into at most 52 segments so the strip stays readable.
 */
export function EpisodeStrip({ total, seen, covered = 0 }: { total: number; seen: number; covered?: number }) {
    const segments = Math.min(total, 52);
    const per = total / Math.max(segments, 1);

    return (
        <div className="k-episodes" aria-hidden="true">
            {Array.from({ length: segments }, (_, index) => {
                const last = Math.ceil((index + 1) * per);
                const state = last <= seen ? 'seen' : last <= covered ? 'covered' : undefined;
                return <i key={index} data-state={state} />;
            })}
        </div>
    );
}
