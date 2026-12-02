import type { CSSProperties, ReactNode } from 'react';

import { Avatar, Wordmark } from './Brand';
import { Portrait } from './Portrait';
import { seriesTheme } from './Theme';

/**
 * A hanko (判子), the vermilion seal pressed on paper in Japan: the mark of a fan's 推し, and the
 * stamp a pilgrim collects at a real place from a story. `glyph` is one character, set in mincho.
 * `fresh` plays the press once, when the fan has just stamped it.
 */
export function Hanko({
    glyph,
    label,
    size = 44,
    square = false,
    fresh = false,
    className,
}: {
    glyph: string;
    label?: string;
    size?: number;
    square?: boolean;
    fresh?: boolean;
    className?: string;
}) {
    return (
        <span
            className={['k-hanko', square ? 'k-hanko--square' : null, className].filter(Boolean).join(' ')}
            style={{ '--k-hanko-size': `${size}px` } as CSSProperties}
            data-fresh={fresh || undefined}
            role={label ? 'img' : undefined}
            aria-label={label}
            aria-hidden={label ? undefined : true}
        >
            {Array.from(glyph)[0] ?? '印'}
        </span>
    );
}

/** Petals drifting down behind a birthday. Decorative, and still when motion is reduced. */
export function Petals({ count = 14 }: { count?: number }) {
    return (
        <span className="k-petals" aria-hidden="true">
            {Array.from({ length: count }, (_, index) => (
                <i
                    key={index}
                    style={
                        {
                            '--x': `${(index * 37) % 100}%`,
                            '--delay': `${-((index * 1.7) % 9)}s`,
                            '--duration': `${7 + ((index * 13) % 6)}s`,
                            '--drift': `${((index * 29) % 60) - 30}px`,
                            '--size': `${7 + ((index * 5) % 6)}px`,
                        } as CSSProperties
                    }
                />
            ))}
        </span>
    );
}

interface CardCharacter {
    name: string;
    name_native: string | null;
    image_url: string | null;
    series: { title: string; theme_colour: string | null } | null;
}

export interface FanCardData {
    profile: { name: string; handle: string; avatar_url: string | null; joined: string };
    oshi: CardCharacter | null;
    number: string;
    url: string;
    qr: string;
    watching: number;
    completed: number;
    stamps: number;
}

/**
 * A fan's card, shaped like a trading card: their 推し large in that series' colour, their name
 * and number, what they've watched and where they've been, and a QR code to their profile.
 * The QR SVG is drawn by Koma's own server from the profile URL.
 */
export function FanCard({ card, footer }: { card: FanCardData; footer?: ReactNode }) {
    const colour = card.oshi?.series?.theme_colour;

    return (
        <article
            className="k-fancard k-themed"
            style={seriesTheme(colour)}
            aria-label={`${card.profile.name}'s fan card`}
        >
            <span className="k-fancard__foil" aria-hidden="true" />
            <header className="k-fancard__top">
                <Wordmark size={16} />
                <span className="k-fancard__kind">Fan card</span>
                <span className="k-fancard__number k-num">{card.number}</span>
            </header>

            <div className="k-fancard__art">
                {card.oshi ? (
                    <>
                        <Portrait
                            name={card.oshi.name}
                            native={card.oshi.name_native}
                            src={card.oshi.image_url}
                            colour={colour}
                            eager
                        />
                        <span className="k-fancard__oshi">
                            <Hanko glyph="推" size={34} />
                            <span>
                                <b>{card.oshi.name}</b>
                                {card.oshi.series ? <small>{card.oshi.series.title}</small> : null}
                            </span>
                        </span>
                    </>
                ) : (
                    <span className="k-fancard__empty">
                        <span className="k-fancard__empty-glyph">推</span>
                        No 推し yet
                    </span>
                )}
            </div>

            <div className="k-fancard__who">
                <Avatar src={card.profile.avatar_url} name={card.profile.name} size={44} />
                <span>
                    <b className="k-fancard__name">{card.profile.name}</b>
                    <small>
                        @{card.profile.handle} · since {card.profile.joined}
                    </small>
                </span>
            </div>

            <dl className="k-fancard__stats">
                <div>
                    <dt>Watching</dt>
                    <dd className="k-num">{card.watching}</dd>
                </div>
                <div>
                    <dt>Completed</dt>
                    <dd className="k-num">{card.completed}</dd>
                </div>
                <div>
                    <dt>Pilgrimages</dt>
                    <dd className="k-num">{card.stamps}</dd>
                </div>
            </dl>

            <footer className="k-fancard__foot">
                <span
                    className="k-fancard__qr"
                    role="img"
                    aria-label={`QR code for ${card.url}`}
                    // Koma's server draws this SVG from the profile URL; nothing else goes in.
                    dangerouslySetInnerHTML={{ __html: card.qr }}
                />
                <span className="k-fancard__scan">
                    <b>Scan to follow</b>
                    <small>{card.url.replace(/^https?:\/\//, '')}</small>
                    {footer}
                </span>
            </footer>
        </article>
    );
}
