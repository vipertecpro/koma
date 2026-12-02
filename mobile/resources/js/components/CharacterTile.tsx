import { Link } from '@inertiajs/react';
import { Portrait } from '@koma/ui';

import type { CharacterCard } from '../types';

/** A character in a cast rail: a portrait in their series' colour, the name, and the native name under it. */
export default function CharacterTile({ character, colour }: { character: CharacterCard; colour?: string | null }) {
    return (
        <Link href={`/characters/${character.slug}`} className="tile">
            <Portrait name={character.name} native={character.name_native} src={character.image_url} colour={colour} />
            <span className="tile__text">
                <span className="tile__title k-clamp-2">{character.name}</span>
                {character.name_native ? (
                    <span className="tile__native">{character.name_native}</span>
                ) : character.kind ? (
                    <span className="tile__meta">{character.kind}</span>
                ) : null}
            </span>
        </Link>
    );
}
