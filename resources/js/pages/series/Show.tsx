import { Head, Link, usePage } from '@inertiajs/react';
import { Avatar, Panel, SeriesCover, buttonClass, formatCount } from '@koma/ui';

import WatchlistControl from '@/components/WatchlistControl';
import AppLayout from '@/layouts/AppLayout';
import SiteLayout from '@/layouts/SiteLayout';
import type { EpisodeLine, PersonSummary, SeriesCard, SharedProps, WatchlistEntry } from '@/types';

interface Props {
    series: SeriesCard;
    synopsis: string | null;
    episodes: EpisodeLine[];
    entry: WatchlistEntry | null;
    friends: PersonSummary[];
}

export default function Show({ series, synopsis, episodes, entry, friends }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const Layout = auth.user ? AppLayout : SiteLayout;

    return (
        <Layout>
            <Head title={series.title} />
            <div className={auth.user ? '' : 'mx-auto max-w-4xl px-[max(16px,env(safe-area-inset-left))] py-8'}>
                <div className="grid gap-6 sm:grid-cols-[200px_1fr]">
                    <SeriesCover id={series.id} title={series.title} native={series.title_native} />
                    <div className="grid content-start gap-3">
                        <p className="font-dot text-xs text-pencil uppercase">
                            {series.format} · {series.status} · {series.season} {series.year} · {series.studio}
                        </p>
                        <h1 className="font-display text-[clamp(30px,5vw,46px)] leading-tight">{series.title}</h1>
                        {series.title_native ? (
                            <p className="font-sfx text-xl text-spot">{series.title_native}</p>
                        ) : null}
                        <div className="flex flex-wrap gap-2">
                            {series.genres.map((genre) => (
                                <span key={genre} className="k-chip">
                                    {genre}
                                </span>
                            ))}
                        </div>
                        <p className="text-pencil">
                            <b className="font-dot text-text">{formatCount(series.watchers_count)}</b> fans have it on
                            their watchlist ·{' '}
                            {series.episodes_count === 1 ? '1 episode' : `${series.episodes_count} episodes`}
                        </p>
                        {auth.user ? (
                            <WatchlistControl series={series} entry={entry} />
                        ) : (
                            <Link href="/join" className={buttonClass('spot', 'justify-self-start')}>
                                Join to track it
                            </Link>
                        )}
                    </div>
                </div>

                {synopsis ? <p className="mt-6 max-w-[66ch] text-lg">{synopsis}</p> : null}

                {friends.length ? (
                    <Panel className="mt-6 p-4">
                        <p className="mb-3 text-sm font-bold">People you follow who are watching</p>
                        <div className="flex flex-wrap gap-3">
                            {friends.map((friend) => (
                                <Link
                                    key={friend.id}
                                    href={`/@${friend.handle}`}
                                    className="flex items-center gap-2 text-sm no-underline"
                                >
                                    <Avatar src={friend.avatar_url} name={friend.name} size={28} />@{friend.handle}
                                </Link>
                            ))}
                        </div>
                    </Panel>
                ) : null}

                <h2 className="mt-10 mb-3 font-display text-2xl">Episodes</h2>
                <ol className="grid gap-2">
                    {episodes.map((episode) => {
                        const seen = entry ? entry.status === 'completed' || entry.progress >= episode.number : false;

                        return (
                            <li key={episode.number}>
                                <Link
                                    href={`/series/${series.slug}/ep/${episode.number}`}
                                    className={`k-panel flex items-center gap-3 p-3 no-underline ${seen ? 'k-tone-light' : ''}`}
                                >
                                    <span className="w-14 font-dot text-spot">
                                        EP {String(episode.number).padStart(2, '0')}
                                    </span>
                                    <span className="min-w-0 flex-1 truncate text-text">{episode.title}</span>
                                    <span className="font-dot text-xs text-pencil">{episode.aired ?? 'NOT AIRED'}</span>
                                    {seen ? <span className="text-xs font-bold">✓</span> : null}
                                </Link>
                            </li>
                        );
                    })}
                </ol>
            </div>
        </Layout>
    );
}
