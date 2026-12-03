import { Form, Head, Link } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass } from '@koma/ui';

import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';

interface Entry {
    id: number;
    action: string;
    actor: string | null;
    subject: string | null;
    details: Record<string, unknown>;
    ip_address: string | null;
    at: string;
}

export default function Audit({ entries, next, action }: { entries: Entry[]; next: number | null; action: string }) {
    return (
        <DeskLayout
            title="Audit log"
            description="Every staff action, newest first. Entries can't be edited or deleted: the app's database role has no permission to."
        >
            <Head title="Audit log · The Desk" />
            <Form action="/desk/audit" method="get" className="mb-4 flex flex-wrap items-center gap-2">
                <label className="sr-only" htmlFor="action">
                    Action starts with
                </label>
                <input
                    id="action"
                    name="action"
                    defaultValue={action}
                    placeholder="Action starts with… e.g. person."
                    className="k-input k-input--search h-9 w-full font-mono text-[13px] sm:w-80"
                />
                <Button type="submit">Filter</Button>
            </Form>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[760px] text-[13px] [&_td]:py-2.5 [&_td]:align-top">
                        <thead>
                            <tr>
                                <th>When</th>
                                <th>Who</th>
                                <th>Action</th>
                                <th>Subject</th>
                                <th>Details</th>
                            </tr>
                        </thead>
                        <tbody>
                            {entries.map((entry) => (
                                <tr key={entry.id}>
                                    <td className="font-mono text-xs whitespace-nowrap text-muted">{entry.at}</td>
                                    <td className="whitespace-nowrap">
                                        {entry.actor ? (
                                            <span className="text-fg">@{entry.actor}</span>
                                        ) : (
                                            <span className="text-subtle">@system</span>
                                        )}
                                    </td>
                                    <td>
                                        <code className="font-mono text-xs font-medium whitespace-nowrap text-fg">
                                            {entry.action}
                                        </code>
                                    </td>
                                    <td className="text-muted">{entry.subject ?? '—'}</td>
                                    <td className="max-w-[360px]">
                                        <code className="font-mono text-xs break-all text-muted">
                                            {JSON.stringify(entry.details)}
                                        </code>
                                        {entry.ip_address ? (
                                            <span className="mt-1 block font-mono text-xs text-subtle">
                                                {entry.ip_address}
                                            </span>
                                        ) : null}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {entries.length === 0 ? (
                    <DeskEmpty title="Nothing recorded yet">Staff actions show up here as they happen.</DeskEmpty>
                ) : (
                    <DeskTableFooter
                        action={
                            next ? (
                                <Link
                                    href={`/desk/audit?action=${encodeURIComponent(action)}&before=${next}`}
                                    className={buttonClass('secondary', '', 'sm')}
                                >
                                    Older
                                    <Icon name="chevronRight" size={14} />
                                </Link>
                            ) : null
                        }
                    >
                        <span className="k-num">{entries.length}</span> {entries.length === 1 ? 'entry' : 'entries'}
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
