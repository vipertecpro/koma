import { usePage } from '@inertiajs/react';

import type { SharedProps } from '@/types';

/** The one-line status a redirect carries, such as "Profile saved." */
export default function Flash() {
    const { status } = usePage<SharedProps>().props;

    if (!status) {
        return null;
    }

    return (
        <div role="status" className="k-toast mb-6">
            {status}
        </div>
    );
}
