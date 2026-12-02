import { Form, Head, Link } from '@inertiajs/react';
import { Button, buttonClass } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';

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
        <DeskLayout title="Audit log">
            <Head title="Audit log · The Desk" />
            <p className="mb-4 max-w-2xl text-sm text-pencil">
                Every staff action, newest first. Entries can't be edited or deleted: the app's database role has no
                permission to.
            </p>
            <Form action="/desk/audit" method="get" className="mb-4 flex flex-wrap items-end gap-2">
                <div>
                    <label className="k-label" htmlFor="action">
                        Action starts with
                    </label>
                    <input id="action" name="action" defaultValue={action} placeholder="person." className="k-input" />
                </div>
                <Button type="submit">Filter</Button>
            </Form>
            <div className="k-panel overflow-x-auto">
                <table className="w-full min-w-[760px] text-sm">
                    <thead className="bg-raised text-left text-xs tracking-wider text-pencil uppercase">
                        <tr>
                            <th className="px-3 py-2">When</th>
                            <th className="px-3 py-2">Who</th>
                            <th className="px-3 py-2">Action</th>
                            <th className="px-3 py-2">Subject</th>
                            <th className="px-3 py-2">Details</th>
                        </tr>
                    </thead>
                    <tbody>
                        {entries.map((entry) => (
                            <tr key={entry.id} className="border-t-2 border-raised align-top">
                                <td className="px-3 py-2 font-dot whitespace-nowrap text-pencil">{entry.at}</td>
                                <td className="px-3 py-2">@{entry.actor ?? 'system'}</td>
                                <td className="px-3 py-2 font-bold">{entry.action}</td>
                                <td className="px-3 py-2">{entry.subject ?? '—'}</td>
                                <td className="px-3 py-2">
                                    <code className="text-xs break-all">{JSON.stringify(entry.details)}</code>
                                    {entry.ip_address ? (
                                        <span className="block font-dot text-xs text-pencil">{entry.ip_address}</span>
                                    ) : null}
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
                {entries.length === 0 ? (
                    <p className="p-6 font-hand text-lg text-pencil">Nothing recorded yet.</p>
                ) : null}
            </div>
            {next ? (
                <Link
                    href={`/desk/audit?action=${encodeURIComponent(action)}&before=${next}`}
                    className={buttonClass('default', 'mt-4')}
                >
                    Older
                </Link>
            ) : null}
        </DeskLayout>
    );
}
