import { Head, Link } from '@inertiajs/react';
import { Panel, Sfx, buttonClass } from '@koma/ui';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

/** Each error is a one-panel gag: a sound effect that fits, and one useful next step. */
const lettering: Record<number, { sfx: string; meaning: string }> = {
    403: { sfx: 'ピタッ', meaning: 'Stopped' },
    404: { sfx: 'ガーン', meaning: 'Shock' },
    419: { sfx: 'シーン', meaning: 'Silence' },
    429: { sfx: 'ゼェゼェ', meaning: 'Out of breath' },
    500: { sfx: 'ドカーン', meaning: 'Boom' },
    503: { sfx: 'ｚｚｚ', meaning: 'Asleep' },
};

export default function Error({ error }: Props) {
    const art = lettering[error.status] ?? lettering[500];

    return (
        <>
            <Head title={`${error.status}`} />
            <div className="grid min-h-dvh place-items-center px-[max(16px,env(safe-area-inset-left))] py-12">
                <Panel tone="light" className="w-full max-w-xl p-8 text-center">
                    <Sfx size="clamp(48px, 10vw, 84px)" tilt={-6} label={art.meaning}>
                        {art.sfx}
                    </Sfx>
                    <p className="mt-4 font-display text-[clamp(56px,12vw,96px)] leading-none">{error.status}</p>
                    <p className="mx-auto mt-3 max-w-[40ch] text-lg">{error.message}</p>
                    <Link href="/" className={buttonClass('spot', 'mt-6')}>
                        Back to Koma
                    </Link>
                </Panel>
            </div>
        </>
    );
}
