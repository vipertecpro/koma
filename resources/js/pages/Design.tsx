import { Head } from '@inertiajs/react';
import {
    BrowseFilterForm,
    Button,
    Disclosure,
    EpisodeStrip,
    Icon,
    Portrait,
    Poster,
    Progress,
    REACTIONS,
    Reaction,
    Sheet,
    SpoilerShield,
    TextField,
    seriesTheme,
} from '@koma/ui';
import type { IconName, ReactionKind } from '@koma/ui';
import { useState } from 'react';
import type { ReactNode } from 'react';

import AppLayout from '@/layouts/AppLayout';

interface Props {
    version: string;
}

const SURFACES = [
    { token: '--k-bg', name: 'Page', use: 'The house lights down' },
    { token: '--k-surface', name: 'Surface', use: 'Cards, menus, inputs' },
    { token: '--k-surface-2', name: 'Surface 2', use: 'Hover, wells' },
    { token: '--k-surface-3', name: 'Surface 3', use: 'Tracks, pressed' },
];

const SIGNALS = [
    { token: '--k-accent', name: 'Sakura', use: 'What you can act on' },
    { token: '--k-airing', name: 'Airing', use: 'On air this season' },
    { token: '--k-warn', name: 'Warn', use: 'Scores, cautions' },
    { token: '--k-danger', name: 'Danger', use: 'Delete, moderation' },
];

/** Colours the importer takes from key art: a sample of how far apart series can feel. */
const THEMES = [
    { colour: '#e0707e', name: 'Ember', native: '炎', title: 'A blade at dusk' },
    { colour: '#6fa8dc', name: 'Tide', native: '海', title: 'Summer, far away' },
    { colour: '#a989e0', name: 'Curse', native: '呪', title: 'Hollow domain' },
    { colour: '#7fc79a', name: 'Field', native: '旅', title: 'After the journey' },
    { colour: '#e5b25a', name: 'Gold', native: '王', title: 'Crown of shadows' },
    { colour: '#d9d9e3', name: 'Ash', native: '巨人', title: 'Beyond the walls' },
];

const ICONS: IconName[] = [
    'home',
    'search',
    'compass',
    'bookmark',
    'user',
    'users',
    'bell',
    'plus',
    'check',
    'star',
    'play',
    'calendar',
    'clock',
    'eye',
    'eyeOff',
    'heart',
    'share',
    'message',
    'edit',
    'trash',
    'lock',
    'shield',
    'globe',
    'sparkle',
];

/** The living style guide: every token and component, drawn by the same code the app uses. */
export default function Design({ version }: Props) {
    return (
        <AppLayout>
            <Head title="Design system" />
            <div className="k-page grid gap-20 pt-10 pb-8 md:pt-16">
                <header className="grid max-w-3xl gap-4">
                    <p className="k-eyebrow m-0">@koma/ui · v{version}</p>
                    <h1 className="m-0 text-[clamp(36px,6vw,64px)] leading-[1] font-semibold tracking-[-0.045em]">
                        Quiet chrome, loud art.
                    </h1>
                    <p className="m-0 text-lg text-muted text-pretty">
                        The interface steps back so key art and characters can carry the colour. Surfaces rise in small
                        steps, borders are hairlines, and one accent marks what you can act on. Each series then brings
                        its own hue, taken from its poster, and its pages take on that mood.
                    </p>
                </header>

                <Chapter title="Colour" note="Dark first, like a cinema; light follows the system setting.">
                    <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                        {[...SURFACES, ...SIGNALS].map((swatch) => (
                            <div key={swatch.token} className="overflow-hidden rounded-lg border border-line">
                                <div
                                    className="h-20 border-b border-line"
                                    style={{ background: `var(${swatch.token})` }}
                                />
                                <div className="grid gap-0.5 p-3">
                                    <b className="text-sm">{swatch.name}</b>
                                    <code className="font-mono text-xs text-subtle">{swatch.token}</code>
                                    <span className="text-xs text-muted">{swatch.use}</span>
                                </div>
                            </div>
                        ))}
                    </div>
                </Chapter>

                <Chapter
                    title="Every series its own colour"
                    note="The importer reads each poster's dominant hue; `seriesTheme` sets it, and `.k-themed` mixes the rest."
                >
                    <div className="grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6">
                        {THEMES.map((theme, index) => (
                            <div
                                key={theme.name}
                                className="k-themed grid gap-3 rounded-lg border border-line p-3"
                                style={seriesTheme(theme.colour)}
                            >
                                <Portrait name={theme.title} native={theme.native} colour={theme.colour} />
                                <div className="grid gap-0.5">
                                    <b className="k-series-ink text-sm">{theme.name}</b>
                                    <code className="font-mono text-xs text-subtle">{theme.colour}</code>
                                </div>
                                <Progress value={3 + index * 2} max={14} label="Sample progress" />
                                <Button variant="primary" size="sm">
                                    Watch
                                </Button>
                            </div>
                        ))}
                    </div>
                </Chapter>

                <Chapter
                    title="Type"
                    note="Geist for the interface, Zen Kaku Gothic for Japanese, Shippori Mincho for titles set large."
                >
                    <div className="grid gap-6">
                        <Specimen family="Geist" role="Interface and reading">
                            <span className="text-[clamp(32px,5vw,56px)] leading-none font-semibold tracking-[-0.045em]">
                                Every series. Every character.
                            </span>
                        </Specimen>
                        <Specimen family="Shippori Mincho" role="Native titles and names, set large">
                            <span className="font-mincho text-[clamp(32px,5vw,56px)] leading-none font-semibold">
                                鬼滅の刃 · 呪術廻戦
                            </span>
                        </Specimen>
                        <Specimen family="Zen Kaku Gothic New" role="Japanese in running text">
                            <span className="font-jp text-xl">おかえり。第12話の感想をどうぞ。</span>
                        </Specimen>
                        <Specimen family="Geist Mono" role="Counts, episode numbers, codes">
                            <span className="font-mono text-xl tabular-nums">EP 12 / 24 · 8.91 · 1,204</span>
                        </Specimen>
                    </div>
                </Chapter>

                <Chapter title="Actions">
                    <div className="grid gap-4">
                        <div className="flex flex-wrap items-center gap-2">
                            <Button variant="primary">Add to watchlist</Button>
                            <Button>Plan to watch</Button>
                            <Button variant="ghost">Cancel</Button>
                            <Button variant="danger">Delete</Button>
                            <Button variant="primary" size="sm">
                                Small
                            </Button>
                            <Button variant="primary" size="lg">
                                Large
                            </Button>
                            <Button className="k-button--icon" aria-label="Search">
                                <Icon name="search" />
                            </Button>
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                            <span className="k-chip">Shonen</span>
                            <span className="k-chip" aria-current="page">
                                Selected
                            </span>
                            <span className="k-chip k-chip--accent">Accent</span>
                            <span className="k-chip k-chip--airing">Airing</span>
                            <span className="k-badge">Badge</span>
                            <kbd className="k-kbd">/</kbd>
                        </div>
                    </div>
                </Chapter>

                <Chapter title="Fields">
                    <form className="grid max-w-md gap-4" onSubmit={(event) => event.preventDefault()}>
                        <TextField
                            label="Display name"
                            name="design-name"
                            defaultValue="Haru"
                            hint="How other fans see you."
                        />
                        <TextField
                            label="Handle"
                            name="design-handle"
                            defaultValue="h"
                            error="Handles need at least 3 characters."
                        />
                        <input
                            className="k-input k-input--search"
                            type="search"
                            placeholder="Search series"
                            aria-label="Search"
                        />
                    </form>
                </Chapter>

                <Chapter
                    title="Posters and portraits"
                    note="Key art loads from its original host; without it, Koma draws one."
                >
                    <div className="grid grid-cols-3 gap-4 sm:grid-cols-6">
                        <Poster id={7} title="Starfall Academy" native="星降る学園" />
                        <Poster id={12} title="The Last Ferry Home" native="終電の渡し" />
                        <Poster id={31} title="Ironbloom" native="鉄の花" />
                        <Portrait name="Haru Sakamoto" native="坂本春" colour="#e0707e" />
                        <Portrait name="Mio Kisaragi" native="如月澪" colour="#6fa8dc" />
                        <Portrait name="Rook" colour="#a989e0" />
                    </div>
                </Chapter>

                <Chapter title="Progress and the spoiler shield">
                    <div className="grid gap-6 md:grid-cols-2">
                        <div className="k-card grid content-start gap-4 p-5">
                            <div className="flex items-baseline justify-between text-sm">
                                <span className="font-medium">Watching</span>
                                <span className="k-num text-subtle">17 / 24</span>
                            </div>
                            <Progress value={17} max={24} label="17 of 24 episodes watched" />
                            <EpisodeStrip total={24} seen={17} covered={3} />
                        </div>
                        <SpoilerShield label="Episode 12">
                            <div className="grid min-h-36 content-center gap-1 p-5">
                                <span className="text-xs text-subtle">@haru_subs · Episode 12</span>
                                <b>The headmaster was the comet all along.</b>
                            </div>
                        </SpoilerShield>
                    </div>
                </Chapter>

                <Chapter
                    title="Disclosures and sheets"
                    note="A disclosure shows a panel of links under its button: Escape, a click outside, leaving it or following a link closes it. A sheet is a modal dialog: a bottom sheet on phones, a card on wider screens."
                >
                    <Overlays />
                </Chapter>

                <Chapter title="Reactions">
                    <ReactionSet />
                </Chapter>

                <Chapter title="Icons" note="Drawn for Koma on a 24-unit grid, 1.75 stroke.">
                    <ul className="m-0 grid list-none grid-cols-4 gap-2 p-0 sm:grid-cols-8 lg:grid-cols-12">
                        {ICONS.map((name) => (
                            <li
                                key={name}
                                className="grid place-items-center gap-2 rounded-md border border-line py-4 text-muted"
                                title={name}
                            >
                                <Icon name={name} size={22} />
                                <span className="text-[10px] text-subtle">{name}</span>
                            </li>
                        ))}
                    </ul>
                </Chapter>
            </div>
        </AppLayout>
    );
}

function Chapter({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
    return (
        <section className="grid gap-5">
            <div className="grid gap-1 border-t border-line pt-5">
                <h2 className="m-0 text-xl font-semibold tracking-[-0.02em]">{title}</h2>
                {note ? <p className="m-0 max-w-[70ch] text-sm text-muted">{note}</p> : null}
            </div>
            {children}
        </section>
    );
}

function Specimen({ family, role, children }: { family: string; role: string; children: ReactNode }) {
    return (
        <div className="grid gap-2 md:grid-cols-[200px_1fr] md:items-baseline">
            <div className="grid gap-0.5">
                <b className="text-sm">{family}</b>
                <span className="text-xs text-subtle">{role}</span>
            </div>
            {children}
        </div>
    );
}

function Overlays() {
    const [sheet, setSheet] = useState(false);
    const [chosen, setChosen] = useState('Nothing chosen yet.');

    return (
        <div className="flex flex-wrap items-start gap-3">
            <Disclosure
                trigger={
                    <>
                        Browse
                        <Icon name="chevronDown" size={14} />
                    </>
                }
                triggerClassName="k-button k-button--secondary"
                panelClassName="k-megamenu"
            >
                <div>
                    <h3>Lists</h3>
                    <ul>
                        <li>
                            <a href="#disclosure">Popular</a>
                        </li>
                        <li>
                            <a href="#disclosure" aria-current="page">
                                Newest
                            </a>
                        </li>
                    </ul>
                </div>
                <div>
                    <h3>Origin</h3>
                    <ul>
                        <li>
                            <a href="#disclosure">
                                Donghua <small>China</small>
                            </a>
                        </li>
                    </ul>
                </div>
                <div className="k-megamenu__genres">
                    <h3>Genres</h3>
                    <ul>
                        {['Action', 'Comedy', 'Drama', 'Mecha'].map((genre) => (
                            <li key={genre}>
                                <a href="#disclosure">{genre}</a>
                            </li>
                        ))}
                    </ul>
                </div>
            </Disclosure>
            <Button onClick={() => setSheet(true)} aria-haspopup="dialog">
                <Icon name="filter" size={15} />
                Filters
            </Button>
            <p className="m-0 self-center text-sm text-subtle">{chosen}</p>
            <Sheet open={sheet} onClose={() => setSheet(false)} title="Filters">
                <BrowseFilterForm
                    key={String(sheet)}
                    value={{ format: 'tv', origin: null, genre: null }}
                    menu={{
                        formats: [
                            { value: 'tv', label: 'TV' },
                            { value: 'movie', label: 'Movies' },
                        ],
                        origins: [
                            { value: 'jp', label: 'Anime' },
                            { value: 'cn', label: 'Donghua' },
                        ],
                        genres: ['Action', 'Romance', 'Slice of life'],
                    }}
                    onApply={(picked) => {
                        setSheet(false);
                        setChosen(Object.values(picked).filter(Boolean).join(' · ') || 'Cleared.');
                    }}
                />
            </Sheet>
        </div>
    );
}

function ReactionSet() {
    const [mine, setMine] = useState<ReactionKind | null>('toutoi');

    return (
        <div className="flex flex-wrap gap-2" role="group" aria-label="Reactions">
            {(Object.keys(REACTIONS) as ReactionKind[]).map((kind, index) => (
                <Reaction
                    key={kind}
                    kind={kind}
                    count={[1204, 846, 210, 38, 12, 97][index] ?? 0}
                    pressed={mine === kind}
                    onToggle={(pressed) => setMine(pressed ? kind : null)}
                />
            ))}
        </div>
    );
}
