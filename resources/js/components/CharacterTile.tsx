import { Link } from '@inertiajs/react';
import { Portrait } from '@koma/ui';

import type { CharacterCard } from '@/types';

/** A character in a cast grid or rail: a portrait, the name, and the native name under it. */
export default function CharacterTile({ character, colour }: { character: CharacterCard; colour?: string | null }) {
    return (
        <Link href={`/characters/${character.slug}`} className="group grid content-start gap-2.5 no-underline">
            <Portrait name={character.name} native={character.name_native} src={character.image_url} colour={colour} />
            <span className="grid gap-0.5">
                <span className="k-clamp-2 text-sm leading-snug font-medium text-fg">{character.name}</span>
                {character.name_native ? (
                    <span className="truncate font-jp text-xs text-subtle">{character.name_native}</span>
                ) : character.kind ? (
                    <span className="truncate text-xs text-subtle">{character.kind}</span>
                ) : null}
            </span>
        </Link>
    );
}
