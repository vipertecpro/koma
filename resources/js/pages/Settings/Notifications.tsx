import { Head } from '@inertiajs/react';
import { useState } from 'react';

import SettingsLayout, { SettingsBody, SettingsSection } from '@/layouts/SettingsLayout';
import { send, sendFailure } from '@/lib/send';
import type { NotificationKind, NotificationSetting } from '@/types';

const LABELS: Record<NotificationKind, { title: string; note: string }> = {
    follow: { title: 'New followers', note: 'When a fan follows you.' },
    reaction: { title: 'Reactions', note: 'When fans react to your posts and comments.' },
    comment: { title: 'Comments', note: 'When fans comment on your posts.' },
    reply: { title: 'Replies', note: 'When fans reply to a comment you started.' },
    mention: { title: 'Mentions', note: 'When a fan writes your @handle in a post or comment.' },
    oshi_birthday: { title: '推し birthdays', note: 'On your 推し’s birthday, in Japan time.' },
    message: { title: 'Messages', note: 'When someone writes to you, one line per conversation.' },
    group_added: { title: 'Group chats', note: 'When a fan adds you to a group chat or invites you to one.' },
    club: { title: 'Clubs', note: 'When someone asks to join a club you run, and when a club lets you in.' },
    page: { title: 'Pages', note: 'When you can post as a page, and the answer to a verification request.' },
    event: { title: 'Events', note: 'A new time or a cancellation, and reminders a day and an hour before.' },
};

/** Which kinds of notification the fan gets. Each switch saves on its own. */
export default function NotificationSettings({ settings }: { settings: NotificationSetting[] }) {
    const [current, setCurrent] = useState(settings);
    const [error, setError] = useState<string | null>(null);

    async function toggle(kind: NotificationKind, enabled: boolean) {
        const before = current;
        setCurrent(current.map((setting) => (setting.kind === kind ? { ...setting, enabled } : setting)));
        setError(null);
        try {
            const reply = await send<{ settings: NotificationSetting[] }>('put', '/settings/notifications', {
                kind,
                enabled,
            });
            setCurrent(reply.settings);
        } catch (failure) {
            setCurrent(before);
            setError(sendFailure(failure));
        }
    }

    return (
        <SettingsLayout>
            <Head title="Notifications" />
            <SettingsSection
                title="Notifications"
                description="Turned off, a kind is never stored, so it can't pile up. What's already there stays."
            >
                <SettingsBody>
                    {error ? (
                        <p className="k-error mb-3" role="status">
                            {error}
                        </p>
                    ) : null}
                    <ul className="m-0 grid list-none gap-0 p-0">
                        {current.map((setting) => (
                            <li
                                key={setting.kind}
                                className="flex items-center justify-between gap-4 border-b border-line py-3 last:border-b-0"
                            >
                                <span className="grid gap-0.5">
                                    <span id={`notify-${setting.kind}`} className="text-sm font-medium">
                                        {LABELS[setting.kind].title}
                                    </span>
                                    <span className="text-xs text-muted">{LABELS[setting.kind].note}</span>
                                </span>
                                <button
                                    type="button"
                                    role="switch"
                                    className="k-switch"
                                    aria-checked={setting.enabled}
                                    aria-labelledby={`notify-${setting.kind}`}
                                    onClick={() => toggle(setting.kind, !setting.enabled)}
                                />
                            </li>
                        ))}
                    </ul>
                </SettingsBody>
            </SettingsSection>
        </SettingsLayout>
    );
}
