import { usePage } from '@inertiajs/react';
import { Icon } from '@koma/ui';
import { useEffect, useState } from 'react';

import type { SharedProps } from '@/types';

/** The one-line status a redirect carries, such as "Profile saved.", shown as a toast for a few seconds. */
export default function Flash() {
    const { status } = usePage<SharedProps>().props;
    const [shown, setShown] = useState(status);

    useEffect(() => {
        setShown(status);
        if (!status) {
            return;
        }
        const timer = window.setTimeout(() => setShown(null), 5000);
        return () => window.clearTimeout(timer);
    }, [status]);

    if (!shown) {
        return null;
    }

    return (
        <div role="status" className="k-toast">
            <Icon name="check" size={18} className="text-airing" />
            {shown}
        </div>
    );
}
