import { Form, Head, Link, router, usePage } from '@inertiajs/react';
import { Button, Card, Icon, TextArea, TextField } from '@koma/ui';
import type { ReactNode } from 'react';

import PersonRow from '@/components/PersonRow';
import { timeAgo } from '@/components/Post';
import VerifiedBadge from '@/components/VerifiedBadge';
import SiteLayout from '@/layouts/SiteLayout';
import { PageKindPicker } from '@/pages/Pages/Create';
import type { SharedProps } from '@/types';
import type { PageDetail, PageManager, PageStanding, PageVerification } from '@/types/community';

interface Props {
    page: PageDetail;
    standing: PageStanding;
    managers: PageManager[];
    verifications: PageVerification[];
    max_managers: number;
}

/** C38: running a page. Managers post as it; the owner also edits it, picks managers and asks for the badge. */
export default function Manage({ page, standing, managers, verifications, max_managers }: Props) {
    const owns = standing.role === 'owner';
    const base = `/pages/${page.slug}`;

    return (
        <SiteLayout>
            <Head title={`Manage ${page.name}`} />
            <div className="k-page grid max-w-[880px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <header className="grid gap-2">
                    <Link
                        href={base}
                        className="flex items-center gap-1.5 text-sm text-muted no-underline hover:text-fg"
                    >
                        <Icon name="chevronLeft" size={14} />
                        {page.name}
                    </Link>
                    <h1 className="m-0 text-[clamp(26px,3.4vw,36px)] leading-tight font-semibold tracking-[-0.03em]">
                        Manage the page
                    </h1>
                    <p className="m-0 text-sm text-muted">
                        {owns
                            ? 'You own this page: its details, its managers and who it belongs to are yours to decide.'
                            : 'As a manager you post as the page. The owner looks after everything else.'}
                    </p>
                </header>

                <Managers base={base} managers={managers} owns={owns} max={max_managers} />
                <Verification base={base} page={page} verifications={verifications} owns={owns} />
                {owns ? <Details base={base} page={page} /> : null}
                {owns ? <Handover base={base} managers={managers} /> : null}
            </div>
        </SiteLayout>
    );
}

function Section({ id, title, hint, children }: { id: string; title: string; hint?: string; children: ReactNode }) {
    return (
        <section id={id} aria-labelledby={`${id}-heading`} className="grid scroll-mt-24 gap-3">
            <div>
                <h2 id={`${id}-heading`} className="m-0 text-base font-semibold tracking-tight">
                    {title}
                </h2>
                {hint ? <p className="mt-1 mb-0 text-sm text-muted">{hint}</p> : null}
            </div>
            {children}
        </section>
    );
}

function Managers({
    base,
    managers,
    owns,
    max,
}: {
    base: string;
    managers: PageManager[];
    owns: boolean;
    max: number;
}) {
    const me = usePage<SharedProps>().props.auth.user?.id;

    return (
        <Section
            id="managers"
            title={`Managers (${managers.length} of ${max})`}
            hint="Everyone here can post as the page. Only you and they can see this list."
        >
            <Card padded={false} className="overflow-hidden">
                <ul className="m-0 list-none divide-y divide-line p-0">
                    {managers.map((manager) => {
                        const self = manager.person.id === me;
                        const removable = manager.role !== 'owner' && (owns || self);

                        return (
                            <li key={manager.person.id}>
                                <PersonRow
                                    person={manager.person}
                                    note={`${manager.role === 'owner' ? 'Owner' : 'Manager'} · added ${timeAgo(manager.added_at)}`}
                                    action={
                                        removable ? (
                                            <Button
                                                size="sm"
                                                variant="ghost"
                                                onClick={() => {
                                                    const question = self
                                                        ? 'Step down? You will stop posting as the page.'
                                                        : `Remove @${manager.person.handle} as a manager?`;
                                                    if (window.confirm(question)) {
                                                        router.delete(`${base}/managers/${manager.person.id}`, {
                                                            preserveScroll: true,
                                                        });
                                                    }
                                                }}
                                            >
                                                {self ? 'Step down' : 'Remove'}
                                            </Button>
                                        ) : null
                                    }
                                />
                            </li>
                        );
                    })}
                </ul>
            </Card>
            {owns ? (
                managers.length >= max ? (
                    <p className="m-0 text-sm text-muted">The page has as many managers as it can. Remove one first.</p>
                ) : (
                    <Form
                        action={`${base}/managers`}
                        method="post"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                        className="flex flex-wrap items-start gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="min-w-0 flex-1">
                                    <TextField
                                        label="Add a manager by handle"
                                        name="handle"
                                        required
                                        maxLength={31}
                                        placeholder="handle"
                                        hint="They can post as the page straight away."
                                        error={errors.handle}
                                    />
                                </div>
                                <Button type="submit" variant="secondary" disabled={processing} className="mt-6">
                                    <Icon name="plus" size={16} />
                                    Add
                                </Button>
                            </>
                        )}
                    </Form>
                )
            ) : null}
        </Section>
    );
}

const statusLabel = { pending: 'Waiting for staff', approved: 'Approved', declined: 'Declined' } as const;

function Verification({
    base,
    page,
    verifications,
    owns,
}: {
    base: string;
    page: PageDetail;
    verifications: PageVerification[];
    owns: boolean;
}) {
    const waiting = verifications.some((request) => request.status === 'pending');

    return (
        <Section
            id="verification"
            title="Verification"
            hint="The badge tells fans the page really is who it says. Staff check what you send them."
        >
            <Card className="grid gap-4">
                {page.verified ? (
                    <p className="m-0 flex items-center gap-2 text-sm">
                        <VerifiedBadge size={18} />
                        This page is verified. Changing its name or kind takes the badge off until staff check again.
                    </p>
                ) : waiting ? (
                    <p className="m-0 flex items-center gap-2 text-sm">
                        <Icon name="clock" size={16} />
                        Your request is waiting for staff. Changing the name or kind withdraws it.
                    </p>
                ) : owns ? (
                    <Form
                        action={`${base}/verification`}
                        method="post"
                        resetOnSuccess
                        options={{ preserveScroll: true }}
                        className="grid gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <TextArea
                                    label="How staff can tell it's you"
                                    name="evidence"
                                    required
                                    rows={3}
                                    maxLength={1000}
                                    hint="For example a link to an official account that mentions this page, or an address on your own site."
                                    error={errors.evidence}
                                />
                                <Button
                                    type="submit"
                                    variant="primary"
                                    disabled={processing}
                                    className="justify-self-start"
                                >
                                    Ask for the badge
                                </Button>
                            </>
                        )}
                    </Form>
                ) : (
                    <p className="m-0 text-sm text-muted">Only the owner can ask for the badge.</p>
                )}
                {verifications.length ? (
                    <ul className="m-0 grid list-none gap-2 p-0">
                        {verifications.map((request) => (
                            <li key={request.id} className="grid gap-1 border-t border-line pt-3 text-sm">
                                <span className="flex flex-wrap items-center gap-2">
                                    <span className={`k-chip${request.status === 'declined' ? ' k-chip--warn' : ''}`}>
                                        {statusLabel[request.status]}
                                    </span>
                                    <span className="text-xs text-subtle">
                                        Asked {timeAgo(request.requested_at)}
                                        {request.requested_by ? ` by @${request.requested_by}` : ''}
                                    </span>
                                </span>
                                {request.note ? <span className="text-muted">Staff said: {request.note}</span> : null}
                            </li>
                        ))}
                    </ul>
                ) : null}
            </Card>
        </Section>
    );
}

function Details({ base, page }: { base: string; page: PageDetail }) {
    return (
        <Section id="details" title="Details" hint="Only the owner sees these.">
            <Card>
                <Form action={base} method="put" options={{ preserveScroll: true }} className="grid gap-4">
                    {({ errors, processing }) => (
                        <>
                            <TextField
                                label="Name"
                                name="name"
                                required
                                maxLength={60}
                                defaultValue={page.name}
                                error={errors.name}
                            />
                            <PageKindPicker value={page.kind} error={errors.kind} />
                            <TextArea
                                label="About"
                                name="about"
                                maxLength={1000}
                                rows={4}
                                defaultValue={page.about}
                                error={errors.about}
                            />
                            <TextField
                                label="Website (optional)"
                                name="website"
                                type="url"
                                maxLength={200}
                                placeholder="https://"
                                defaultValue={page.website ?? ''}
                                error={errors.website}
                            />
                            <Button
                                type="submit"
                                variant="primary"
                                disabled={processing}
                                className="justify-self-start"
                            >
                                Save
                            </Button>
                        </>
                    )}
                </Form>
            </Card>
        </Section>
    );
}

function Handover({ base, managers }: { base: string; managers: PageManager[] }) {
    const candidates = managers.filter((manager) => manager.role !== 'owner');

    return (
        <Section
            id="handover"
            title="Hand the page over"
            hint="The new owner takes over its details and its managers. You stay on as a manager."
        >
            <Card>
                {candidates.length === 0 ? (
                    <p className="m-0 text-sm text-muted">Add a manager first; you can hand the page to them.</p>
                ) : (
                    <Form
                        action={`${base}/owner`}
                        method="post"
                        options={{ preserveScroll: true }}
                        transform={(data) => ({ user: Number(data.user) })}
                        onBefore={() => window.confirm('Hand the page over? Only the new owner can give it back.')}
                        className="flex flex-wrap items-end gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <label className="grid min-w-0 flex-1 gap-1.5 text-sm">
                                    <span className="font-medium">New owner</span>
                                    <select name="user" required className="k-select h-10" defaultValue="">
                                        <option value="" disabled>
                                            Pick a manager
                                        </option>
                                        {candidates.map((manager) => (
                                            <option key={manager.person.id} value={manager.person.id}>
                                                {manager.person.name} (@{manager.person.handle})
                                            </option>
                                        ))}
                                    </select>
                                    {errors.user ? <span className="k-error">{errors.user}</span> : null}
                                </label>
                                <Button type="submit" variant="danger" disabled={processing}>
                                    Hand it over
                                </Button>
                            </>
                        )}
                    </Form>
                )}
            </Card>
        </Section>
    );
}
