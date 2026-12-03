import { Form, Head, Link } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass } from '@koma/ui';

import { kindLabel } from '@/components/PageTile';
import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';
import type { PageKind } from '@/types/community';

interface Row {
    id: number;
    slug: string;
    name: string;
    kind: PageKind;
    followers_count: number;
    verified: boolean;
    suspended: boolean;
    waiting: boolean;
    owner: string | null;
    created: string;
}

type State = '' | 'waiting' | 'verified' | 'suspended';

interface Filters {
    q: string;
    state: State;
}

const tabs: { state: State; label: string }[] = [
    { state: '', label: 'All' },
    { state: 'waiting', label: 'Asking for the badge' },
    { state: 'verified', label: 'Verified' },
    { state: 'suspended', label: 'Suspended' },
];

const empty: Record<State, string> = {
    '': 'No pages',
    waiting: 'Nobody is waiting',
    verified: 'Nothing verified',
    suspended: 'Nothing suspended',
};

/** A17: every page, newest first, with the verification queue one tab away. */
export default function Index({ pages, next, filters }: { pages: Row[]; next: number | null; filters: Filters }) {
    const tab = (state: State) =>
        `/desk/pages?${new URLSearchParams({ ...(state ? { state } : {}), ...(filters.q ? { q: filters.q } : {}) })}`;
    const nextUrl = () =>
        `/desk/pages?${new URLSearchParams({ q: filters.q, state: filters.state, before: String(next) })}`;

    return (
        <DeskLayout
            title="Pages"
            description="Pages for studios, creators and fan groups. Verify the real ones; suspend the ones that break the rules."
        >
            <Head title="Pages · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which pages">
                    {tabs.map((option) => (
                        <Link
                            key={option.state}
                            href={tab(option.state)}
                            className="k-tab"
                            aria-current={filters.state === option.state ? 'page' : undefined}
                        >
                            {option.label}
                        </Link>
                    ))}
                </nav>
                <Form action="/desk/pages" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
                    {filters.state ? <input type="hidden" name="state" value={filters.state} /> : null}
                    <label className="sr-only" htmlFor="q">
                        Page name or address
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Name or address"
                        className="k-input k-input--search h-9 text-sm sm:w-56"
                        type="search"
                    />
                    <Button type="submit" size="sm">
                        Search
                    </Button>
                </Form>
            </div>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[680px] [&_td]:py-2.5">
                        <thead>
                            <tr>
                                <th>Page</th>
                                <th>Owner</th>
                                <th>State</th>
                                <th className="text-right">Followers</th>
                                <th>Made</th>
                            </tr>
                        </thead>
                        <tbody>
                            {pages.map((page) => (
                                <tr key={page.id}>
                                    <td>
                                        <Link
                                            href={`/desk/pages/${page.id}`}
                                            className="group grid rounded-xs no-underline"
                                        >
                                            <span className="font-medium text-fg group-hover:text-accent">
                                                {page.name}
                                            </span>
                                            <span className="font-mono text-xs text-subtle">
                                                /pages/{page.slug} · #{page.id}
                                            </span>
                                        </Link>
                                    </td>
                                    <td className="text-muted">{page.owner ? `@${page.owner}` : '—'}</td>
                                    <td>
                                        <span className="flex flex-wrap gap-1.5">
                                            <span className="k-chip">{kindLabel(page.kind)}</span>
                                            {page.verified ? <span className="k-chip">Verified</span> : null}
                                            {page.waiting ? <span className="k-chip k-chip--warn">Waiting</span> : null}
                                            {page.suspended ? (
                                                <span className="k-chip k-chip--danger">Suspended</span>
                                            ) : null}
                                        </span>
                                    </td>
                                    <td className="k-num">{page.followers_count}</td>
                                    <td className="whitespace-nowrap text-muted">{page.created}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {pages.length === 0 ? (
                    <DeskEmpty title={empty[filters.state]}>
                        {filters.q ? 'Try a shorter search.' : 'Pages show up here as fans make them.'}
                    </DeskEmpty>
                ) : (
                    <DeskTableFooter
                        action={
                            next ? (
                                <Link href={nextUrl()} className={buttonClass('secondary', '', 'sm')}>
                                    Older
                                    <Icon name="chevronRight" size={14} />
                                </Link>
                            ) : null
                        }
                    >
                        <span className="k-num">{pages.length}</span> {pages.length === 1 ? 'page' : 'pages'} shown
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
