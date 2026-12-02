import { useRef } from 'react';

import { pop } from '../motion';

/**
 * Koma's reaction set: sound effects anime fans already use. The kana is what people see;
 * the meaning is the accessible name and the hover hint.
 */
export const REACTIONS = {
    doki: { kana: 'ドキドキ', romaji: 'doki doki', meaning: 'Love it' },
    toutoi: { kana: '尊い', romaji: 'toutoi', meaning: 'Precious' },
    waku: { kana: 'ワクワク', romaji: 'waku waku', meaning: 'So hyped' },
    www: { kana: 'ｗｗｗ', romaji: 'www', meaning: 'Laughing' },
    gusun: { kana: 'ぐすん', romaji: 'gusun', meaning: 'Sad' },
    gogogo: { kana: 'ゴゴゴ', romaji: 'go go go', meaning: 'Epic' },
} as const;

export type ReactionKind = keyof typeof REACTIONS;

export function formatCount(count: number): string {
    if (count >= 1_000_000) {
        return `${(count / 1_000_000).toFixed(count >= 10_000_000 ? 0 : 1)}M`;
    }

    if (count >= 1_000) {
        return `${(count / 1_000).toFixed(count >= 10_000 ? 0 : 1)}K`;
    }

    return String(count);
}

export function Reaction({
    kind,
    count,
    pressed,
    onToggle,
}: {
    kind: ReactionKind;
    count: number;
    pressed: boolean;
    onToggle?: (pressed: boolean) => void;
}) {
    const sfx = useRef<HTMLSpanElement>(null);
    const reaction = REACTIONS[kind];

    function toggle() {
        if (!pressed) {
            pop(sfx.current);
        }

        onToggle?.(!pressed);
    }

    return (
        <button
            type="button"
            className="k-reaction"
            aria-pressed={pressed}
            aria-label={`${reaction.meaning} (${reaction.romaji}), ${count}`}
            title={`${reaction.romaji}: ${reaction.meaning}`}
            onClick={toggle}
        >
            <span ref={sfx} className="k-reaction__jp" aria-hidden="true">
                {reaction.kana}
            </span>
            <span className="k-reaction__count" aria-hidden="true">
                {formatCount(count)}
            </span>
        </button>
    );
}
