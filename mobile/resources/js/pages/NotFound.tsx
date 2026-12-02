import { Head, Link } from '@inertiajs/react';
import { buttonClass } from '@koma/ui';

import AppShell from '../components/AppShell';

/** A fan, series or character the API doesn't know. Fans lead back to your profile, the rest to the catalogue. */
export default function NotFound({ handle }: { handle: string | null }) {
    const home = handle ? { href: '/me', label: 'Back to my profile' } : { href: '/series', label: 'Browse series' };

    return (
        <AppShell title="Not found" back={home.href}>
            <Head title="Not found" />

            <section className="lost" aria-labelledby="lost-title">
                <span className="lost__code k-num" aria-hidden="true">
                    404
                </span>
                <h2 id="lost-title" className="lost__title">
                    {handle ? `No fan called @${handle}` : 'Nothing here'}
                </h2>
                <p className="lost__text">
                    {handle
                        ? 'They may have changed their handle, or the account is gone.'
                        : 'It may have moved, or the link is wrong.'}
                </p>
                <Link href={home.href} className={buttonClass()}>
                    {home.label}
                </Link>
            </section>
        </AppShell>
    );
}
