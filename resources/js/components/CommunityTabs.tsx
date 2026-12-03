import { Link, usePage } from '@inertiajs/react';

/** Track C (community): one row of tabs across the community's places, so each is a tap away. */
const places = [
    { href: '/clubs', label: 'Clubs' },
    { href: '/pages', label: 'Pages' },
    { href: '/events', label: 'Events' },
];

export default function CommunityTabs() {
    const url = usePage().url;

    return (
        <nav className="k-tabs" aria-label="Community">
            {places.map((place) => (
                <Link
                    key={place.href}
                    href={place.href}
                    className="k-tab"
                    aria-current={url === place.href || url.startsWith(`${place.href}?`) ? 'page' : undefined}
                >
                    {place.label}
                </Link>
            ))}
        </nav>
    );
}
