import { Head } from '@inertiajs/react';
import { Panel } from '@koma/ui';
import { useEffect, useState } from 'react';

import SettingsLayout from '@/layouts/SettingsLayout';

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
        {
            value: 'system',
            label: 'Match my device',
            note: 'Paper by day, ink by night, following your system setting.',
        },
        { value: 'light', label: 'Paper', note: 'Black ink on light paper, the way manga is printed.' },
        { value: 'dark', label: 'Inking at night', note: 'Light lines on a dark desk.' },
    ];

    return (
        <SettingsLayout>
            <Head title="Appearance" />
            <fieldset className="grid gap-3">
                <legend className="mb-2 font-display text-2xl">Theme</legend>
                {options.map((option) => (
                    <label key={option.value} className="k-panel flex cursor-pointer items-start gap-3 p-4">
                        <input
                            type="radio"
                            name="theme"
                            value={option.value}
                            checked={theme === option.value}
                            onChange={() => setTheme(option.value)}
                            className="mt-1"
                        />
                        <span>
                            <b className="block">{option.label}</b>
                            <span className="text-sm text-pencil">{option.note}</span>
                        </span>
                    </label>
                ))}
            </fieldset>
            <Panel className="mt-8 p-4">
                <label className="k-check">
                    <input
                        type="checkbox"
                        checked={motion === 'reduced'}
                        onChange={(event) => setMotion(event.target.checked ? 'reduced' : 'full')}
                    />
                    Reduce motion on Koma, even if my device allows it
                </label>
            </Panel>
        </SettingsLayout>
    );
}
