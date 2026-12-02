import { Head } from '@inertiajs/react';
import { Backdrop, FanCard as Card, seriesTheme } from '@koma/ui';
import type { FanCardData } from '@koma/ui';

import AppShell from '../components/AppShell';
import ScanButton from '../components/ScanButton';
import type { CharacterSpotlight } from '../types';

/**
 * The fan's card, made to be shown: at a convention or a screening, a friend scans the code and
 * lands on the profile. The code holds nothing but the link.
 */
export default function FanCard({ card }: { card: FanCardData & { oshi: CharacterSpotlight | null } }) {
    const colour = card.oshi?.series?.theme_colour;

    return (
        <AppShell title="Fan card" back="/me" immersive>
            <Head title="Fan card" />
            <div className="themed-page k-themed fancard-page" style={seriesTheme(colour)}>
                <Backdrop src={card.oshi?.image_url ?? card.oshi?.series?.cover_url} />
                <p className="k-eyebrow fancard-page__eyebrow">
                    <span className="kana">ファンカード</span> · Fan card
                </p>
                <Card card={card} />
                <p className="quiet fancard-page__hint">Friends scan it with Koma or any camera to open your profile.</p>
                <ScanButton block />
            </div>
        </AppShell>
    );
}
