import { Form, Head, Link, router, usePage } from '@inertiajs/react';
import { Button, EmptyState, Icon, buttonClass } from '@koma/ui';
import { useState } from 'react';

import CommunityTabs from '@/components/CommunityTabs';
import PageTile from '@/components/PageTile';
import SiteLayout from '@/layouts/SiteLayout';
import type { SharedProps } from '@/types';
import { PAGE_KINDS } from '@/types/community';
import type { PageCard, PageKind } from '@/types/community';

/** C37: pages for studios, creators and fan groups, most-followed first. */
export default function Index({
    pages,
    next,
    q,
    kind,
    mine,
}: {
    pages: PageCard[];
    next: string | null;
    q: string;
    kind: PageKind | '';
    mine: PageCard[];
}) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    const [loading, setLoading] = useState(false);
    const href = (value: PageKind | '') =>
        `/pages${value || q ? `?${new URLSearchParams({ ...(value ? { kind: value } : {}), ...(q ? { q } : {}) })}` : ''}`;

    return (
        <SiteLayout>
            <Head title="Pages" />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <CommunityTabs />
                <header className="grid gap-4 md:grid-cols-[minmax(0,1fr)_auto] md:items-end">
                    <div>
                        <p className="k-eyebrow">Straight from the source</p>
                        <h1 className="mt-1 mb-2 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                            Pages
                        </h1>
                        <p className="m-0 max-w-prose text-sm text-muted">
                            Studios, creators and fan groups posting as themselves. A badge means Koma's staff checked
                            the page is who it says it is.
                        </p>
                    </div>
                    <Link href={signedIn ? '/pages/new' : '/login'} className={buttonClass('primary')}>
                        <Icon name="plus" size={16} />
                        Make a page
                    </Link>
                </header>

                {mine.length > 0 ? (
                    <section aria-labelledby="mine-heading" className="grid gap-3">
                        <h2 id="mine-heading" className="m-0 text-base font-semibold tracking-tight">
                            Pages you manage
                        </h2>
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                            {mine.map((page) => (
                                <PageTile key={page.slug} page={page} />
                            ))}
                        </div>
                    </section>
                ) : null}

                <section aria-labelledby="all-heading" className="grid gap-3">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <nav className="k-segmented" aria-label="Kind of page">
                            {[{ value: '' as const, label: 'All' }, ...PAGE_KINDS].map((option) => (
                                <Link
                                    key={option.value}
                                    href={href(option.value)}
                                    aria-current={kind === option.value ? 'page' : undefined}
                                >
                                    {option.label}
                                </Link>
                            ))}
                        </nav>
                        <Form action="/pages" method="get" className="w-full sm:w-72">
                            {kind ? <input type="hidden" name="kind" value={kind} /> : null}
                            <label htmlFor="page-search" className="sr-only">
                                Search pages
                            </label>
                            <input
                                id="page-search"
                                name="q"
                                type="search"
                                defaultValue={q}
                                placeholder="Search pages"
                                className="k-input k-input--search h-9 text-sm"
                            />
                        </Form>
                    </div>
                    <h2 id="all-heading" className="sr-only">
                        {q ? `Pages matching “${q}”` : 'Most-followed pages'}
                    </h2>
                    {pages.length === 0 ? (
                        <EmptyState title={q ? 'No pages by that name' : 'No pages yet'}>
                            {q ? 'Try a shorter search.' : 'Make the first one for your studio, art or group.'}
                        </EmptyState>
                    ) : (
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                            {pages.map((page) => (
                                <PageTile key={page.slug} page={page} />
                            ))}
                        </div>
                    )}
                    {next ? (
                        <div className="mt-3 flex justify-center">
                            <Button
                                disabled={loading}
                                onClick={() =>
                                    router.reload({
                                        only: ['pages', 'next'],
                                        data: { before: next, q: q || undefined, kind: kind || undefined },
                                        onStart: () => setLoading(true),
                                        onFinish: () => setLoading(false),
                                    })
                                }
                            >
                                {loading ? 'Loading…' : 'More pages'}
                            </Button>
                        </div>
                    ) : null}
                </section>
            </div>
        </SiteLayout>
    );
}
