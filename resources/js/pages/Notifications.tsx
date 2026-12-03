import { Head, InfiniteScroll, Link, router } from '@inertiajs/react';
import { Button, EmptyState, buttonClass } from '@koma/ui';
import { useState } from 'react';

import { NotificationItem } from '@/components/Notifications';
import AppLayout from '@/layouts/AppLayout';
import { send, sendFailure } from '@/lib/send';
import type { AppNotification } from '@/types';

/**
 * What happened while the fan was away, the latest first. Opening the page marks nothing read:
 * the fan opens an item, or marks them all.
 */
export default function Notifications({ notifications }: { notifications: { data: AppNotification[] } }) {
    const [read, setRead] = useState<Set<number>>(() => new Set());
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const items = notifications.data.map((item) => (read.has(item.id) ? { ...item, read: true } : item));
    const anyUnread = items.some((item) => !item.read);

    async function readAll() {
        setBusy(true);
        setError(null);
        try {
            await send('post', '/notifications/read', {});
            setRead(new Set(items.map((item) => item.id)));
            router.reload({ only: ['unread'] });
        } catch (failure) {
            setError(sendFailure(failure));
        } finally {
            setBusy(false);
        }
    }

    return (
        <AppLayout>
            <Head title="Notifications" />
            <header className="k-page flex flex-wrap items-end justify-between gap-3 pt-8 md:pt-12">
                <div className="grid gap-1.5">
                    <p className="k-eyebrow m-0">
                        <span className="font-jp">通知</span> · Only you can see this
                    </p>
                    <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                        Notifications
                    </h1>
                </div>
                <div className="flex items-center gap-2">
                    <Link href="/settings/notifications" className={buttonClass('ghost', '', 'sm')}>
                        Settings
                    </Link>
                    <Button variant="secondary" size="sm" onClick={readAll} disabled={busy || !anyUnread}>
                        Mark all read
                    </Button>
                </div>
            </header>

            <main className="k-page mt-6 max-w-[640px] pb-16">
                {error ? (
                    <p className="k-error mb-3" role="status">
                        {error}
                    </p>
                ) : null}
                {items.length === 0 ? (
                    <EmptyState
                        title="Nothing yet"
                        action={
                            <Link href="/home" className={buttonClass('primary', '', 'sm')}>
                                Go to your feed
                            </Link>
                        }
                    >
                        When fans follow you, react to or comment on your posts, or mention you, it shows up here. So
                        does your 推し's birthday.
                    </EmptyState>
                ) : (
                    <InfiniteScroll
                        data="notifications"
                        preserveUrl
                        buffer={600}
                        manualAfter={5}
                        itemsElement="#notification-items"
                        loading={<p className="m-0 py-4 text-center text-sm text-muted">Loading…</p>}
                        next={({ fetch, hasMore, loading, manualMode }) =>
                            hasMore && manualMode && !loading ? (
                                <Button variant="secondary" onClick={fetch}>
                                    Show more
                                </Button>
                            ) : null
                        }
                    >
                        {({ loading }) => (
                            <ul id="notification-items" aria-busy={loading} className="k-notices">
                                {items.map((item) => (
                                    <NotificationItem
                                        key={item.id}
                                        item={item}
                                        onRead={(id) => setRead((now) => new Set(now).add(id))}
                                    />
                                ))}
                            </ul>
                        )}
                    </InfiniteScroll>
                )}
            </main>
        </AppLayout>
    );
}
