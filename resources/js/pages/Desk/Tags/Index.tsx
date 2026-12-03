import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Icon, formatCount } from '@koma/ui';
import { useState } from 'react';

import { timeAgo } from '@/components/Post';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';

interface DeskTag {
    id: number;
    name: string;
    posts_count: number;
    last_used_at: string | null;
    hidden: { at: string; by: string | null; reason: string | null } | null;
}

interface Filters {
    q: string;
    state: 'all' | 'hidden';
}

/** Hashtags, newest first, for staff to find and hide abusive ones. Hiding keeps the posts. */
export default function Index({ tags, older, filters }: { tags: DeskTag[]; older: number | null; filters: Filters }) {
    const [loading, setLoading] = useState(false);
    const tab = (state: Filters['state']) =>
        `/desk/tags?${new URLSearchParams({ state, ...(filters.q ? { q: filters.q } : {}) })}`;

    return (
        <DeskLayout
            title="Tags"
            description="Every hashtag fans have used. A hidden tag has no page and never trends; its posts stay up."
        >
            <Head title="Tags · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which tags">
                    <Link
                        href={tab('all')}
                        className="k-tab"
                        aria-current={filters.state === 'all' ? 'page' : undefined}
                    >
                        All
                    </Link>
                    <Link
                        href={tab('hidden')}
                        className="k-tab"
                        aria-current={filters.state === 'hidden' ? 'page' : undefined}
                    >
                        Hidden
                    </Link>
                </nav>
                <Form action="/desk/tags" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
                    <input type="hidden" name="state" value={filters.state} />
                    <label className="sr-only" htmlFor="q">
                        Tag starts with
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="#tag"
                        maxLength={51}
                        className="k-input k-input--search h-9 text-sm sm:w-56"
                        type="search"
                    />
                    <Button type="submit" size="sm">
                        Find
                    </Button>
                </Form>
            </div>

            {tags.length === 0 ? (
                <DeskEmpty title={filters.state === 'hidden' ? 'Nothing hidden' : 'No tags'}>
                    {filters.q ? `No tags start with ${filters.q}.` : 'Tags show up here as fans use them.'}
                </DeskEmpty>
            ) : (
                <ul className="m-0 grid max-w-[760px] list-none gap-2 p-0">
                    {tags.map((tag) => (
                        <TagRow key={tag.id} tag={tag} />
                    ))}
                    {older ? (
                        <li className="justify-self-center">
                            <Button
                                disabled={loading}
                                onClick={() =>
                                    router.reload({
                                        only: ['tags', 'older'],
                                        data: { before: older },
                                        onStart: () => setLoading(true),
                                        onFinish: () => setLoading(false),
                                    })
                                }
                            >
                                {loading ? 'Loading…' : 'Older tags'}
                            </Button>
                        </li>
                    ) : null}
                </ul>
            )}
        </DeskLayout>
    );
}

function TagRow({ tag }: { tag: DeskTag }) {
    const [hiding, setHiding] = useState(false);

    return (
        <li className="k-card grid gap-2 px-4 py-3">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                {tag.hidden ? (
                    <span className="min-w-0 font-semibold break-all">#{tag.name}</span>
                ) : (
                    <Link href={`/tags/${encodeURIComponent(tag.name)}`} className="min-w-0 font-semibold break-all">
                        #{tag.name}
                    </Link>
                )}
                <span className="text-sm text-muted">
                    <span className="k-num">{formatCount(tag.posts_count)}</span> live{' '}
                    {tag.posts_count === 1 ? 'post' : 'posts'}
                    {tag.last_used_at ? ` · last used ${timeAgo(tag.last_used_at)}` : ''}
                </span>
                <span className="ml-auto flex items-center gap-2">
                    {tag.hidden ? (
                        <>
                            <span className="k-chip k-chip--danger">
                                <Icon name="eyeOff" size={13} />
                                Hidden
                            </span>
                            <Button
                                size="sm"
                                onClick={() => router.delete(`/desk/tags/${tag.id}/hiding`, { preserveScroll: true })}
                            >
                                Show again
                            </Button>
                        </>
                    ) : hiding ? null : (
                        <Button size="sm" variant="danger" onClick={() => setHiding(true)}>
                            Hide
                        </Button>
                    )}
                </span>
            </div>
            {tag.hidden ? (
                <p className="m-0 text-sm text-muted">
                    {tag.hidden.reason ?? 'No reason given'}
                    {tag.hidden.by ? ` · by @${tag.hidden.by}` : ''}
                </p>
            ) : null}
            {hiding && !tag.hidden ? (
                <Form
                    action={`/desk/tags/${tag.id}/hiding`}
                    method="post"
                    options={{ preserveScroll: true }}
                    className="flex flex-wrap items-center gap-2"
                    onSuccess={() => setHiding(false)}
                >
                    {({ errors, processing }) => (
                        <>
                            <label className="sr-only" htmlFor={`reason-${tag.id}`}>
                                Reason, for the audit log
                            </label>
                            <input
                                id={`reason-${tag.id}`}
                                name="reason"
                                required
                                maxLength={300}
                                placeholder="Reason, for the audit log"
                                className="k-input h-9 min-w-0 flex-1 text-sm"
                                aria-invalid={errors.reason ? true : undefined}
                                autoFocus
                            />
                            <Button size="sm" variant="ghost" onClick={() => setHiding(false)}>
                                Cancel
                            </Button>
                            <Button type="submit" size="sm" variant="danger" disabled={processing}>
                                Hide tag
                            </Button>
                            {errors.reason ? <span className="k-error w-full">{errors.reason}</span> : null}
                        </>
                    )}
                </Form>
            ) : null}
        </li>
    );
}
