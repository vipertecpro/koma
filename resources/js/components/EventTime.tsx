/**
 * Track C (community): when an event happens, in the reader's own time zone.
 *
 * Times arrive as UTC instants with the host's zone beside them. A reader whose browser gives no
 * real zone (empty, UTC or `Etc/*`, common on locked-down machines) sees Japan and India time, the
 * two zones most of Koma's fans are in, instead of a UTC time they'd have to convert themselves.
 * When the host's clock differs from the reader's, the host's time follows, so "doors at 7" still
 * makes sense.
 */

const FALLBACK = [
    { zone: 'Asia/Tokyo', label: 'JST' },
    { zone: 'Asia/Kolkata', label: 'IST' },
];

/** The reader's IANA zone, or '' when the browser doesn't say. */
export function readerZone(): string {
    try {
        return Intl.DateTimeFormat().resolvedOptions().timeZone ?? '';
    } catch {
        return '';
    }
}

export function isAmbiguous(zone: string): boolean {
    return zone === '' || zone === 'UTC' || zone.startsWith('Etc/');
}

/** "Tokyo" for Asia/Tokyo, "Buenos Aires" for America/Argentina/Buenos_Aires. */
export function zoneCity(zone: string): string {
    return (zone.split('/').pop() ?? zone).replace(/_/g, ' ');
}

function parts(iso: string, zone: string) {
    const date = new Date(iso);
    const day = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short', timeZone: zone });
    const time = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', timeZone: zone });

    return { day: day.format(date), time: time.format(date) };
}

/** "Sat 20 Dec, 21:00–23:00", or both days when it runs past midnight. */
export function formatRange(startsAt: string, endsAt: string, zone: string): string {
    const start = parts(startsAt, zone);
    const end = parts(endsAt, zone);

    return start.day === end.day
        ? `${start.day}, ${start.time}–${end.time}`
        : `${start.day}, ${start.time} – ${end.day}, ${end.time}`;
}

/** The day and month in the reader's zone, for the date block on a tile. */
export function calendarDay(iso: string, zone = readerZone()): { day: string; month: string } {
    const date = new Date(iso);
    const options = isAmbiguous(zone) ? { timeZone: FALLBACK[0].zone } : { timeZone: zone };

    return {
        day: new Intl.DateTimeFormat('en-GB', { day: 'numeric', ...options }).format(date),
        month: new Intl.DateTimeFormat('en-GB', { month: 'short', ...options }).format(date),
    };
}

/** The lines to show: the reader's time first, then the host's or the fallback zones. */
export function timeLines(startsAt: string, endsAt: string, hostZone: string, zone = readerZone()): string[] {
    if (isAmbiguous(zone)) {
        return FALLBACK.map((fallback) => `${formatRange(startsAt, endsAt, fallback.zone)} ${fallback.label}`);
    }

    const mine = formatRange(startsAt, endsAt, zone);
    const theirs = formatRange(startsAt, endsAt, hostZone);

    return mine === theirs ? [`${mine} your time`] : [`${mine} your time`, `${theirs} in ${zoneCity(hostZone)}`];
}

export default function EventTime({
    startsAt,
    endsAt,
    timeZone,
    compact = false,
}: {
    startsAt: string;
    endsAt: string;
    timeZone: string;
    compact?: boolean;
}) {
    const [first, ...rest] = timeLines(startsAt, endsAt, timeZone);

    return (
        <span className="grid">
            <time dateTime={startsAt} className={compact ? 'text-sm text-fg' : 'font-medium text-fg'}>
                {first}
            </time>
            {rest.map((line) => (
                <span key={line} className={compact ? 'text-xs text-subtle' : 'text-sm text-muted'}>
                    {line}
                </span>
            ))}
        </span>
    );
}
