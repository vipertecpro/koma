import { Head } from '@inertiajs/react';
import {
    Balloon,
    Button,
    FocusLines,
    Panel,
    REACTIONS,
    Reaction,
    Sfx,
    SpoilerShield,
    Timesheet,
    ToneImage,
    panelCut,
    pop,
    prefersReducedMotion,
} from '@koma/ui';
import type { ReactionKind } from '@koma/ui';
import { useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { Blossom } from '@/components/art/Blossom';
import { City } from '@/components/art/City';
import SiteLayout from '@/layouts/SiteLayout';

interface Props {
    version: string;
}

const swatches = [
    { token: '--k-paper', name: 'Paper', use: 'Page background' },
    { token: '--k-sheet', name: 'Sheet', use: 'Panels and inputs' },
    { token: '--k-ink', name: 'Ink', use: 'Text, outlines, panel borders' },
    { token: '--k-pencil', name: 'Pencil', use: 'Secondary text' },
    { token: '--k-spot', name: 'Spot pink', use: 'Brand, primary actions, love' },
    { token: '--k-marker', name: 'Highlighter', use: 'New, mentions, selected' },
    { token: '--k-alert', name: 'Red pen', use: 'Live, delete, moderation' },
    { token: '--k-ok', name: 'Signal', use: 'OK states, admin only' },
];

const faces = [
    {
        family: 'Dela Gothic One',
        role: 'Headlines, names, volume covers',
        className: 'font-display text-[clamp(30px,4vw,48px)]',
        sample: '今夜の第12話 Episode 12 tonight',
    },
    {
        family: 'Rampart One',
        role: 'Sound effects and reactions only',
        className: 'font-sfx text-[clamp(32px,4.5vw,52px)] text-spot',
        sample: 'ドキドキ ゴゴゴ',
    },
    {
        family: 'Zen Kaku Gothic New',
        role: 'UI and reading text',
        className: 'text-lg',
        sample: 'Haru and 212 others reacted to your fan art from Starfall Academy.',
    },
    {
        family: 'Yusei Magic',
        role: 'Margin notes, empty states, the red pen',
        className: 'font-hand text-[clamp(22px,3vw,28px)]',
        sample: 'No spoilers here. Go watch it first!',
    },
    {
        family: 'DotGothic16',
        role: 'Episode codes, counters, timestamps',
        className: 'font-dot text-[clamp(24px,3.4vw,36px)]',
        sample: 'EP 12 · 24F · 02:14',
    },
];

export default function Design({ version }: Props) {
    return (
        <SiteLayout>
            <Head title="Design system" />

            <div className="mx-auto max-w-6xl px-[max(16px,env(safe-area-inset-left))] py-12">
                <p className="font-dot text-sm text-pencil">@koma/ui v{version}</p>
                <h1 className="mt-2 font-display text-[clamp(40px,6vw,72px)] leading-none">Two-ink print</h1>
                <p className="mt-4 max-w-[66ch] text-lg text-pencil">
                    Koma's design system, live. Black ink plus spot inks, the way doujinshi are printed. Shading is
                    always screentone dots, never gradients or soft shadows. Every component lives in{' '}
                    <code>packages/ui</code> and is shared with the mobile app. No UI kit, no animation library.
                </p>

                <Chapter code="01" title="Palette">
                    <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                        {swatches.map((swatch) => (
                            <Panel key={swatch.token}>
                                <span
                                    className="block h-20 border-b-[2.5px] border-ink"
                                    style={{ background: `var(${swatch.token})` }}
                                />
                                <span className="block px-3 py-2">
                                    <b className="block">{swatch.name}</b>
                                    <span className="text-sm text-pencil">{swatch.use}</span>
                                    <code className="mt-1 block text-xs">{swatch.token}</code>
                                </span>
                            </Panel>
                        ))}
                    </div>
                    <div className="mt-3 grid grid-cols-3 gap-3">
                        <Panel tone="light" className="h-20" aria-label="Light screentone" />
                        <Panel tone="normal" className="h-20" aria-label="Screentone" />
                        <Panel tone="dense" className="h-20" aria-label="Dense screentone" />
                    </div>
                </Chapter>

                <Chapter code="02" title="Type">
                    <div className="grid gap-2.5">
                        {faces.map((face) => (
                            <Panel
                                key={face.family}
                                className="grid items-center gap-2 px-5 py-4 md:grid-cols-[220px_1fr] md:gap-5"
                            >
                                <span className="text-sm text-pencil">
                                    <b className="block text-base text-text">{face.family}</b>
                                    {face.role}
                                </span>
                                <span className={face.className}>{face.sample}</span>
                            </Panel>
                        ))}
                    </div>
                </Chapter>

                <Chapter code="03" title="Lettering">
                    <div className="grid gap-3 md:grid-cols-3">
                        <Panel className="grid min-h-44 place-items-center p-4">
                            <Balloon>Watch party in 10!</Balloon>
                        </Panel>
                        <Panel className="grid min-h-44 place-items-center p-4">
                            <Balloon kind="shout">THE TWIST!!!</Balloon>
                        </Panel>
                        <Panel className="grid min-h-44 place-items-center p-4">
                            <Balloon kind="whisper">this message disappears</Balloon>
                        </Panel>
                    </div>
                    <div className="mt-3 flex flex-wrap items-center gap-3">
                        <Button variant="spot">Primary action</Button>
                        <Button>Secondary action</Button>
                        <span className="k-chip">Chip</span>
                        <span className="k-chip k-chip--marker">Highlighted chip</span>
                        <span className="k-hl">highlighted text</span>
                    </div>
                </Chapter>

                <Chapter code="04" title="Reactions">
                    <ReactionSet />
                </Chapter>

                <Chapter code="05" title="Motion">
                    <p className="mb-4 max-w-[66ch] text-pencil">
                        Native browser features only: animatable custom properties, View Transitions, the Web Animations
                        API and CSS spring easing. Everything turns off with reduced motion.
                    </p>
                    <div className="grid gap-3 md:grid-cols-3">
                        <ToneDemo />
                        <CutDemo />
                        <BurstDemo />
                        <SfxDemo />
                        <Demo
                            title="Tape peel"
                            note="Spoilers sit under tape; revealing one is always a deliberate tap."
                        >
                            <SpoilerShield label="EP 12" className="h-full w-full">
                                <div className="grid h-full place-items-center p-3 text-center font-bold">
                                    The comet was the headmaster.
                                </div>
                            </SpoilerShield>
                        </Demo>
                        <TimesheetDemo />
                    </div>
                </Chapter>
            </div>
        </SiteLayout>
    );
}

function Chapter({ code, title, children }: { code: string; title: string; children: ReactNode }) {
    return (
        <section className="mt-14">
            <div className="mb-4 flex items-baseline gap-3">
                <span className="bg-ink px-2 font-dot text-sm text-paper">CH.{code}</span>
                <h2 className="font-display text-3xl">{title}</h2>
            </div>
            {children}
        </section>
    );
}

function Demo({
    title,
    note,
    action,
    children,
}: {
    title: string;
    note: string;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <Panel className="grid content-start gap-3 p-4">
            <div className="relative grid h-44 place-items-center overflow-hidden border-2 border-ink bg-sheet">
                {children}
            </div>
            <div className="flex items-center justify-between gap-2">
                <h3 className="font-display text-xl">{title}</h3>
                {action}
            </div>
            <p className="text-sm text-pencil">{note}</p>
        </Panel>
    );
}

function ReactionSet() {
    const [pressed, setPressed] = useState<ReactionKind | null>(null);

    return (
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {(Object.keys(REACTIONS) as ReactionKind[]).map((kind) => (
                <Panel key={kind} className="flex items-center gap-4 p-4">
                    <Reaction
                        kind={kind}
                        count={pressed === kind ? 1 : 0}
                        pressed={pressed === kind}
                        onToggle={(on) => setPressed(on ? kind : null)}
                    />
                    <span className="text-sm">
                        <b className="block">{REACTIONS[kind].meaning}</b>
                        <span className="text-pencil">{REACTIONS[kind].romaji}</span>
                    </span>
                </Panel>
            ))}
        </div>
    );
}

function ToneDemo() {
    const [run, setRun] = useState(0);

    return (
        <Demo
            title="Tone in"
            note="Images appear as screentone dots that grow until they join. It replaces blurry placeholders."
            action={<Button onClick={() => setRun((count) => count + 1)}>Replay</Button>}
        >
            <ToneImage key={run} className="h-full w-full">
                <Blossom className="block h-44 w-full" />
            </ToneImage>
        </Demo>
    );
}

function CutDemo() {
    const [city, setCity] = useState(true);

    return (
        <Demo
            title="Panel cut"
            note="Page changes cut in on a diagonal, like a manga gutter, using the View Transitions API."
            action={<Button onClick={() => panelCut(() => setCity((current) => !current))}>Next panel</Button>}
        >
            <div className="h-full w-full [view-transition-name:k-panel-cut]">
                {city ? <City className="block h-full w-full" /> : <Blossom className="block h-full w-full" />}
            </div>
        </Demo>
    );
}

function BurstDemo() {
    const [burst, setBurst] = useState(0);

    return (
        <Demo
            title="Focus lines"
            note="Big moments get a burst: going live, a shout, a milestone. Rare, so they still mean something."
            action={<Button onClick={() => setBurst((count) => count + 1)}>Go live</Button>}
        >
            {burst > 0 && !prefersReducedMotion() ? <FocusLines key={burst} burst /> : null}
            <span className="relative z-[1] border-[2.5px] border-ink bg-alert px-4 py-1.5 font-display text-2xl text-white">
                ON AIR
            </span>
        </Demo>
    );
}

function SfxDemo() {
    const lettering = useRef<HTMLSpanElement>(null);
    const kinds = Object.keys(REACTIONS) as ReactionKind[];
    const [index, setIndex] = useState(1);

    function next() {
        setIndex((current) => (current + 1) % kinds.length);
        requestAnimationFrame(() => pop(lettering.current));
    }

    return (
        <Demo
            title="Sound effect pop"
            note="Reactions stamp in with an overshoot and a tilt, the way lettering sits on a page."
            action={<Button onClick={next}>React</Button>}
        >
            <span className="k-tone absolute inset-0" />
            <span ref={lettering} className="relative inline-block -rotate-8">
                <Sfx size={56}>{REACTIONS[kinds[index]].kana}</Sfx>
            </span>
        </Demo>
    );
}

function TimesheetDemo() {
    const [frame, setFrame] = useState(-1);

    function play() {
        if (prefersReducedMotion()) {
            setFrame(11);
            return;
        }

        let current = 0;
        const timer = window.setInterval(() => {
            setFrame(current);
            current += 1;

            if (current > 12) {
                window.clearInterval(timer);
                setFrame(-1);
            }
        }, 83);
    }

    return (
        <Demo
            title="Timesheet"
            note="The reel scrubber steps cell by cell like an animator's timesheet, at 12 frames per second."
            action={<Button onClick={play}>Play</Button>}
        >
            <div className="w-[92%]">
                <Timesheet frames={12} current={frame} />
            </div>
        </Demo>
    );
}
