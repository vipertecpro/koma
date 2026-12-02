import { Head, Link } from '@inertiajs/react';
import { Icon, Wordmark, buttonClass } from '@koma/ui';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

/** Errors stay calm: the status code large, what went wrong in one line, and the way home. */
export default function Error({ error }: Props) {
    return (
        <>
            <Head title={`${error.status}`} />
            <div className="relative isolate flex min-h-dvh flex-col items-center overflow-hidden px-4 pt-[max(40px,env(safe-area-inset-top))] pb-[max(40px,env(safe-area-inset-bottom))]">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 -z-10 bg-[radial-gradient(ellipse_44%_40%_at_50%_42%,var(--k-accent-soft),transparent_70%)]"
                />
                <Link href="/" aria-label="Koma home" className="rounded-sm no-underline">
                    <Wordmark size={20} />
                </Link>

                <main className="my-auto grid justify-items-center py-16 text-center">
                    <p className="k-num m-0 bg-[linear-gradient(to_bottom,var(--k-text),var(--k-text-3))] bg-clip-text text-[clamp(88px,22vw,152px)] leading-none font-medium tracking-[-0.06em] text-transparent forced-colors:bg-none forced-colors:text-[color:CanvasText]">
                        {error.status}
                    </p>
                    <h1 className="mt-6 mb-0 max-w-[40ch] text-lg font-medium tracking-tight text-fg">
                        {error.message}
                    </h1>
                    <Link href="/" className={buttonClass('primary', 'mt-8')}>
                        <Icon name="home" size={16} />
                        Back to Koma
                    </Link>
                </main>
            </div>
        </>
    );
}
