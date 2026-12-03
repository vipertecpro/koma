import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextArea, TextField } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';

/** C35: starting a club. The starter becomes its owner and first member. */
export default function Create({ max_owned }: { max_owned: number }) {
    return (
        <AppLayout>
            <Head title="Start a club" />
            <div className="k-page grid max-w-[640px] gap-6 pt-8 sm:pt-12">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">Start a club</h1>
                    <Link href="/clubs" className="text-sm text-muted no-underline hover:text-fg">
                        Cancel
                    </Link>
                </div>
                <Form action="/clubs" method="post" className="k-card grid gap-5 p-4 sm:p-6">
                    {({ errors, processing }) => (
                        <>
                            <TextField label="Name" name="name" required maxLength={60} error={errors.name} />
                            <TextArea
                                label="What it's about"
                                name="description"
                                rows={3}
                                maxLength={500}
                                hint="Shown to everyone, even for a private club."
                                error={errors.description}
                            />
                            <TextField
                                label="About a series (optional)"
                                name="series"
                                placeholder="The series' address, such as frieren"
                                hint="Its slug from the series page's address."
                                error={errors.series}
                            />
                            <ClubVisibility error={errors.visibility} />
                            <p className="m-0 text-sm text-subtle">You can run up to {max_owned} clubs at a time.</p>
                            <div className="flex justify-end">
                                <Button type="submit" disabled={processing}>
                                    Start the club
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </div>
        </AppLayout>
    );
}

/** Public or private, with what each means, as two radio cards. */
export function ClubVisibility({ value = 'public', error }: { value?: string; error?: string }) {
    const options = [
        { value: 'public', label: 'Public', hint: 'Anyone can read it and join.' },
        {
            value: 'private',
            label: 'Private',
            hint: 'Anyone can find it. Only members read it, and moderators let people in. A private club stays private.',
        },
    ];
    // A private club stays private, so its settings offer nothing else.
    const locked = value === 'private';

    return (
        <fieldset className="m-0 grid gap-2 border-0 p-0">
            <legend className="k-label mb-1.5">Who can read it</legend>
            <div className="grid gap-2 sm:grid-cols-2">
                {options.map((option) => (
                    <label
                        key={option.value}
                        className="k-card grid cursor-pointer gap-1 p-3 has-[:checked]:border-accent"
                    >
                        <span className="flex items-center gap-2 text-sm font-medium">
                            <input
                                type="radio"
                                name="visibility"
                                value={option.value}
                                defaultChecked={option.value === value}
                                disabled={locked && option.value !== 'private'}
                                className="k-check"
                            />
                            {option.label}
                        </span>
                        <span className="text-xs text-muted">{option.hint}</span>
                    </label>
                ))}
            </div>
            {error ? (
                <span className="k-error" role="alert">
                    {error}
                </span>
            ) : null}
        </fieldset>
    );
}
