import { Head, Link } from '@inertiajs/react';
import { Panel, buttonClass } from '@koma/ui';

import AppShell from '../components/AppShell';

export default function NotFound({ handle }: { handle: string | null }) {
    return (
        <AppShell title="Not found" back="/me">
            <Head title="Not found" />

            <Panel tone="light" className="placeholder">
                <p className="k-hand">{handle ? `No fan called @${handle} here.` : 'Nothing here.'}</p>
                <Link href="/me" className={buttonClass()}>
                    Back to my profile
                </Link>
            </Panel>
        </AppShell>
    );
}
