import { Link } from '@inertiajs/react';
import { Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';

/**
 * Sign-up and log-in: one centred card on the page background, under a faint accent glow, so
 * the form is the only thing asking for attention. `footer` holds the "New here? Join" line.
 */
export default function AuthLayout({
    title,
    subtitle,
    footer,
    children,
}: {
    title: string;
    subtitle?: ReactNode;
    footer?: ReactNode;
    children: ReactNode;
}) {
    return (
        <div className="relative isolate flex min-h-dvh flex-col items-center overflow-hidden px-4 pt-[max(40px,env(safe-area-inset-top))] pb-[max(40px,env(safe-area-inset-bottom))] sm:pt-20">
            <Glow />

            <Link href="/" aria-label="Koma home" className="rounded-sm no-underline">
                <Wordmark size={20} />
            </Link>

            <main className="mt-8 w-full max-w-[400px] sm:mt-10">
                <div className="k-card px-5 py-6 shadow-[var(--k-shadow-2)] sm:px-8 sm:py-8">
                    <h1 className="m-0 text-2xl font-semibold tracking-tight">{title}</h1>
                    {subtitle ? <p className="mt-1.5 mb-0 text-sm text-muted">{subtitle}</p> : null}
                    <div className="mt-6">{children}</div>
                </div>
                {footer ? <div className="mt-6 text-center text-sm text-muted">{footer}</div> : null}
            </main>

            <Flash />
        </div>
    );
}

/** A soft accent bloom with the faintest screentone under it, fading out before the card ends. */
function Glow() {
    return (
        <div aria-hidden="true" className="pointer-events-none absolute inset-x-0 top-0 -z-10 h-[560px]">
            <div className="absolute inset-0 bg-[radial-gradient(ellipse_56%_60%_at_50%_0%,var(--k-accent-soft),transparent_72%)]" />
            <div className="k-tone absolute inset-0 [mask-image:radial-gradient(ellipse_48%_56%_at_50%_0%,black,transparent_78%)]" />
        </div>
    );
}
