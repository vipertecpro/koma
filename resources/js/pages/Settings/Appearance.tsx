import { Head } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import SettingsLayout, { SettingsBody, SettingsSection } from '@/layouts/SettingsLayout';

type Theme = 'system' | 'light' | 'dark';

function read(key: string, fallback: string): string {
    try {
        return localStorage.getItem(key) ?? fallback;
    } catch {
        return fallback;
    }
}

/** Theme and motion live in this browser only, so they apply before the page even loads. */
export default function Appearance() {
    const [theme, setTheme] = useState<Theme>(() => read('koma.theme', 'system') as Theme);
    const [motion, setMotion] = useState(() => read('koma.motion', 'full'));

    useEffect(() => {
        const root = document.documentElement;
        if (theme === 'system') {
            root.removeAttribute('data-theme');
        } else {
            root.setAttribute('data-theme', theme);
        }
        root.toggleAttribute('data-reduced-motion', motion === 'reduced');
        try {
            localStorage.setItem('koma.theme', theme);
            localStorage.setItem('koma.motion', motion);
        } catch {
            // Private windows can refuse storage; the choice still applies for this visit...
        }
    }, [theme, motion]);

    const options: { value: Theme; label: string; note: string }[] = [
        { value: 'system', label: 'System', note: 'Follows your device, light by day and dark by night.' },
        { value: 'light', label: 'Light', note: 'Bright surfaces for daylight reading.' },
        { value: 'dark', label: 'Dark', note: 'Dim, like a cinema, so key art stands out.' },
    ];

    return (
        <SettingsLayout>
            <Head title="Appearance" />
            <SettingsSection title="Theme" description="Saved in this browser, so it applies before the page loads.">
                <SettingsBody>
                    <fieldset className="m-0 min-w-0 border-0 p-0">
                        <legend className="sr-only">Theme</legend>
                        <div className="grid gap-4 sm:grid-cols-3">
                            {options.map((option) => (
                                <label key={option.value} className="group cursor-pointer">
                                    <span className="relative block aspect-[16/10] overflow-hidden rounded-md border border-line-strong transition-[border-color,box-shadow] duration-150 group-hover:border-[color-mix(in_oklab,var(--k-text)_26%,transparent)] group-has-[:checked]:border-transparent group-has-[:checked]:shadow-[0_0_0_2px_var(--k-accent)]">
                                        <ThemePreview theme={option.value} />
                                    </span>
                                    <span className="mt-3 flex items-start gap-2.5">
                                        <input
                                            type="radio"
                                            name="theme"
                                            value={option.value}
                                            checked={theme === option.value}
                                            onChange={() => setTheme(option.value)}
                                            className="k-check mt-0.5"
                                        />
                                        <span className="min-w-0">
                                            <span className="block text-sm font-medium text-fg">{option.label}</span>
                                            <span className="block text-sm text-muted">{option.note}</span>
                                        </span>
                                    </span>
                                </label>
                            ))}
                        </div>
                    </fieldset>
                </SettingsBody>
            </SettingsSection>

            <SettingsSection title="Motion" description="Transitions, hover lifts and the like.">
                <SettingsBody>
                    <label className="flex cursor-pointer items-start gap-3">
                        <input
                            type="checkbox"
                            checked={motion === 'reduced'}
                            onChange={(event) => setMotion(event.target.checked ? 'reduced' : 'full')}
                            className="k-check mt-0.5"
                        />
                        <span className="min-w-0">
                            <span className="block text-sm font-medium text-fg">Reduce motion on Koma</span>
                            <span className="block text-sm text-muted">Even if my device allows it.</span>
                        </span>
                    </label>
                </SettingsBody>
            </SettingsSection>
        </SettingsLayout>
    );
}

/** The two themes' own colours, so each preview shows its theme whichever one is active. */
const palettes = {
    dark: { bg: '#0a0b0e', surface: '#13151a', line: 'rgb(255 255 255 / 0.1)', text: '#eef0f3', muted: '#6d7380' },
    light: { bg: '#f6f6f8', surface: '#ffffff', line: 'rgb(17 19 24 / 0.1)', text: '#111318', muted: '#8a909c' },
} as const;

/** A tiny page in the theme: a header, a card and the accent. "System" shows both, cut on a diagonal. */
function ThemePreview({ theme }: { theme: Theme }) {
    if (theme === 'system') {
        return (
            <>
                <MiniPage palette={palettes.light} />
                <span className="absolute inset-0 [clip-path:polygon(62%_0,100%_0,100%_100%,38%_100%)]">
                    <MiniPage palette={palettes.dark} />
                </span>
            </>
        );
    }

    return <MiniPage palette={palettes[theme]} />;
}

function MiniPage({ palette }: { palette: (typeof palettes)[keyof typeof palettes] }) {
    return (
        <span aria-hidden="true" className="absolute inset-0 block p-3" style={{ background: palette.bg }}>
            <span className="flex items-center gap-1.5">
                <span className="size-2.5 rounded-[3px] bg-accent-fill" />
                <span className="h-1.5 w-10 rounded-full opacity-60" style={{ background: palette.muted }} />
            </span>
            <span
                className="mt-3 block rounded-[6px] p-2.5"
                style={{ background: palette.surface, boxShadow: `inset 0 0 0 1px ${palette.line}` }}
            >
                <span className="block h-1.5 w-3/4 rounded-full opacity-85" style={{ background: palette.text }} />
                <span
                    className="mt-1.5 block h-1.5 w-1/2 rounded-full opacity-60"
                    style={{ background: palette.muted }}
                />
                <span className="mt-2.5 block h-3 w-8 rounded-[3px] bg-accent-fill" />
            </span>
        </span>
    );
}
