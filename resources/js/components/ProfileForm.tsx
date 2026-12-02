import { Form } from '@inertiajs/react';
import { Avatar, Button, TextArea, TextField } from '@koma/ui';
import { useState } from 'react';

import type { Profile } from '@/types';

/** Name, handle, photo, cover, bio, pronouns and links. Used when joining and in settings. */
export default function ProfileForm({
    profile,
    action,
    submitLabel,
}: {
    profile: Profile;
    action: string;
    submitLabel: string;
}) {
    const [avatarPreview, setAvatarPreview] = useState<string | null>(profile.avatar_url);
    const [coverPreview, setCoverPreview] = useState<string | null>(profile.cover_url);

    function preview(file: File | undefined, set: (url: string | null) => void) {
        if (file) {
            set(URL.createObjectURL(file));
        }
    }

    return (
        <Form action={action} method="post" className="grid gap-5" options={{ preserveScroll: true }}>
            {({ errors, processing, progress }) => (
                <>
                    <div className="k-panel overflow-hidden">
                        <div
                            className="k-tone h-32 bg-raised bg-cover bg-center"
                            style={coverPreview ? { backgroundImage: `url(${coverPreview})` } : undefined}
                        />
                        <div className="flex flex-wrap items-end gap-4 px-4 pb-4">
                            <div className="-mt-10">
                                <Avatar src={avatarPreview} name={profile.name} size={88} />
                            </div>
                            <div className="flex flex-wrap gap-2 text-sm">
                                <label className="k-button cursor-pointer">
                                    Photo
                                    <input
                                        type="file"
                                        name="avatar"
                                        accept="image/jpeg,image/png,image/webp"
                                        className="sr-only"
                                        onChange={(event) => preview(event.target.files?.[0], setAvatarPreview)}
                                    />
                                </label>
                                <label className="k-button cursor-pointer">
                                    Cover
                                    <input
                                        type="file"
                                        name="cover"
                                        accept="image/jpeg,image/png,image/webp"
                                        className="sr-only"
                                        onChange={(event) => preview(event.target.files?.[0], setCoverPreview)}
                                    />
                                </label>
                            </div>
                        </div>
                    </div>
                    {errors.avatar ? <span className="k-error">{errors.avatar}</span> : null}
                    {errors.cover ? <span className="k-error">{errors.cover}</span> : null}

                    <TextField
                        label="Name"
                        name="name"
                        defaultValue={profile.name}
                        required
                        maxLength={60}
                        error={errors.name}
                    />
                    <TextField
                        label="Handle"
                        name="handle"
                        defaultValue={profile.handle}
                        required
                        maxLength={30}
                        error={errors.handle}
                    />
                    <TextArea
                        label="Bio"
                        name="bio"
                        defaultValue={profile.bio ?? ''}
                        maxLength={160}
                        hint="Up to 160 characters. What are you watching?"
                        error={errors.bio}
                    />
                    <TextField
                        label="Pronouns"
                        name="pronouns"
                        defaultValue={profile.pronouns ?? ''}
                        maxLength={30}
                        error={errors.pronouns}
                    />
                    <TextArea
                        label="Links"
                        name="links"
                        defaultValue={profile.links.map((link) => link.url).join('\n')}
                        hint="One per line, up to four. Portfolio, commissions, other sites."
                        error={errors.links}
                    />
                    {progress ? <progress value={progress.percentage} max="100" className="w-full" /> : null}
                    <Button type="submit" variant="spot" disabled={processing}>
                        {processing ? 'Saving…' : submitLabel}
                    </Button>
                </>
            )}
        </Form>
    );
}
