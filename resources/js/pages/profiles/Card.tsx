import { Head, Link } from '@inertiajs/react';
import { Backdrop, Button, FanCard, Icon, buttonClass, seriesTheme } from '@koma/ui';
import type { FanCardData } from '@koma/ui';
import { useState } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { CharacterSpotlight } from '@/types';

type Card = FanCardData & { oshi: CharacterSpotlight | null };

/**
 * A fan's card, to show at a convention or a screening: friends scan the code with the Koma app
 * (or any camera) and land on the profile, ready to follow.
 */
export default function CardPage({ card }: { card: Card }) {
    const [copied, setCopied] = useState(false);
    const colour = card.oshi?.series?.theme_colour;

    async function share() {
        const data = { title: `${card.profile.name} on Koma`, url: card.url };
        if (typeof navigator.share === 'function') {
            await navigator.share(data).catch(() => undefined);
            return;
        }
        await navigator.clipboard?.writeText(card.url);
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2200);
    }

    return (
        <AppLayout>
            <Head title={`${card.profile.name}'s fan card`} />
            <div className="k-themed relative isolate overflow-hidden" style={seriesTheme(colour)}>
                <Backdrop src={card.oshi?.image_url ?? card.oshi?.series?.cover_url} />
                <div className="k-page grid justify-items-center gap-8 pt-8 pb-16 md:pt-14">
                    <div className="grid justify-items-center gap-2 text-center">
                        <p className="k-eyebrow m-0">
                            <span className="font-jp">ファンカード</span> · Fan card
                        </p>
                        <h1 className="m-0 text-[clamp(26px,4vw,38px)] leading-tight font-semibold tracking-[-0.03em]">
                            {card.profile.name}
                        </h1>
                    </div>

                    <FanCard card={card} />

                    <div className="flex flex-wrap justify-center gap-2">
                        <Button variant="primary" onClick={share}>
                            <Icon name={copied ? 'check' : 'share'} size={16} />
                            {copied ? 'Link copied' : 'Share card'}
                        </Button>
                        <Link href={`/@${card.profile.handle}`} className={buttonClass('secondary')}>
                            Profile
                        </Link>
                        {card.oshi ? (
                            <Link href={`/characters/${card.oshi.slug}`} className={buttonClass('ghost')}>
                                {card.oshi.name}
                            </Link>
                        ) : null}
                    </div>

                    <p className="m-0 max-w-[46ch] text-center text-sm text-muted">
                        Scan the code with the Koma app, or any phone camera, to open the profile. The code holds
                        nothing but the link.
                    </p>
                </div>
            </div>
        </AppLayout>
    );
}
