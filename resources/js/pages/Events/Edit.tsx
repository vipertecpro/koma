import { Head, Link } from '@inertiajs/react';

import AppLayout from '@/layouts/AppLayout';
import { EventForm } from '@/pages/Events/Create';
import type { EventDetail } from '@/types/community';

/** C40: the host team changes an event. The host stays the same. */
export default function Edit({ event }: { event: EventDetail }) {
    return (
        <AppLayout>
            <Head title={`Edit ${event.title}`} />
            <div className="k-page grid max-w-[720px] gap-6 pt-8 sm:pt-12">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">Edit the event</h1>
                    <Link href={`/events/${event.id}`} className="text-sm text-muted no-underline hover:text-fg">
                        Cancel
                    </Link>
                </div>
                <EventForm action={`/events/${event.id}`} method="put" event={event} submit="Save" />
            </div>
        </AppLayout>
    );
}
