import { Link } from '@inertiajs/react';
import { Balloon, FocusLines, Panel, Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import { City } from '@/components/art/City';
import Flash from '@/components/Flash';

/** Sign-up and log-in screens: a manga panel on one side, the form on the other. */
export default function AuthLayout({
    title,
    lettering,
    children,
}: {
    title: string;
    lettering: string;
    children: ReactNode;
}) {
    return (
        <div className="grid min-h-dvh lg:grid-cols-[1fr_minmax(420px,520px)]">
            <div className="hidden border-r-[2.5px] border-ink lg:grid lg:grid-rows-[1fr_auto] lg:gap-3 lg:p-6">
                <Panel className="relative overflow-hidden">
                    <City className="absolute inset-0 h-full w-full" />
                </Panel>
                <Panel className="relative grid min-h-48 place-items-center overflow-hidden">
                    <FocusLines />
                    <Balloon className="relative z-[1] text-xl">{lettering}</Balloon>
                </Panel>
            </div>

            <div className="flex flex-col px-[max(20px,env(safe-area-inset-left))] py-8">
                <Link href="/" className="no-underline" aria-label="Koma home">
                    <Wordmark size={26} />
                </Link>
                <div className="my-auto w-full max-w-md self-center py-10">
                    <h1 className="mb-6 font-display text-[clamp(30px,4vw,40px)] leading-tight">{title}</h1>
                    <Flash />
                    {children}
                </div>
            </div>
        </div>
    );
}
