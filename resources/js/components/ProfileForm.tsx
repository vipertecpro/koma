import { Form } from '@inertiajs/react';
import { Avatar, Button, Progress, TextArea, TextField, buttonClass } from '@koma/ui';
import { useState } from 'react';

import type { Profile } from '@/types';

/**
 * Name, handle, photo, cover, bio, pronouns and links. Used when joining and in settings, so it
 * draws the inside of a card (body and footer) and leaves the card itself to the page.
 */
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

    const upload = buttonClass(
        'secondary',
        'cursor-pointer has-[:focus-visible]:shadow-[var(--k-focus)] has-[:focus-visible]:outline-none',
        'sm',
    );

    return (
        <Form action={action} method="post" className="grid" options={{ preserveScroll: true }}>
            {({ errors, processing, progress }) => (
                <>
                    <div className="grid gap-5 p-4 sm:p-6">
                        <div className="overflow-hidden rounded-md border border-line bg-bg-raised">
                            <div
                                className="k-tone h-28 bg-surface-2 bg-cover bg-center sm:h-36"
                                style={coverPreview ? { backgroundImage: `url(${coverPreview})` } : undefined}
                            />
                            <div className="flex flex-wrap items-end justify-between gap-3 px-4 pb-4">
                                <div className="-mt-9 rounded-full bg-bg-raised p-1">
                                    <Avatar src={avatarPreview} name={profile.name} size={80} />
                                </div>
                                <div className="flex flex-wrap gap-2">
                                    <label className={upload}>
                                        Photo
                                        <input
                                            type="file"
                                            name="avatar"
                                            accept="image/jpeg,image/png,image/webp"
                                            className="sr-only"
                                            onChange={(event) => preview(event.target.files?.[0], setAvatarPreview)}
                                        />
                                    </label>
                                    <label className={upload}>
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
                        {errors.avatar || errors.cover ? (
                            <div className="-mt-2 grid gap-1">
                                {errors.avatar ? <span className="k-error">{errors.avatar}</span> : null}
                                {errors.cover ? <span className="k-error">{errors.cover}</span> : null}
                            </div>
                        ) : null}

                        <div className="grid gap-4 sm:grid-cols-2">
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
                        </div>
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
                            className="sm:max-w-60"
                            error={errors.pronouns}
                        />
                        <TextArea
                            label="Links"
                            name="links"
                            defaultValue={profile.links.map((link) => link.url).join('\n')}
                            hint="One per line, up to four. Portfolio, commissions, other sites."
                            error={errors.links}
                        />
                        {progress ? (
                            <Progress value={progress.percentage ?? 0} max={100} label="Uploading your images" />
                        ) : null}
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line bg-bg-raised px-4 py-3 sm:px-6">
                        <p className="m-0 text-sm text-subtle">JPEG, PNG or WebP for the photo and cover.</p>
                        <Button type="submit" variant="primary" disabled={processing} className="ml-auto">
                            {processing ? 'Saving…' : submitLabel}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
