import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextArea, TextField } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';
import { PAGE_KINDS } from '@/types/community';
import type { PageKind } from '@/types/community';

/** C37: making a page. The maker owns it and can add managers later. */
export default function Create({ max_owned }: { max_owned: number }) {
    return (
        <AppLayout>
            <Head title="Make a page" />
            <div className="k-page grid max-w-[640px] gap-6 pt-8 sm:pt-12">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">Make a page</h1>
                    <Link href="/pages" className="text-sm text-muted no-underline hover:text-fg">
                        Cancel
                    </Link>
                </div>
                <Form action="/pages" method="post" className="k-card grid gap-5 p-4 sm:p-6">
                    {({ errors, processing }) => (
                        <>
                            <TextField label="Name" name="name" required maxLength={60} error={errors.name} />
                            <PageKindPicker error={errors.kind} />
                            <TextArea
                                label="About"
                                name="about"
                                rows={4}
                                maxLength={1000}
                                hint="Who you are and what you post. Shown to everyone."
                                error={errors.about}
                            />
                            <TextField
                                label="Website (optional)"
                                name="website"
                                type="url"
                                maxLength={200}
                                placeholder="https://"
                                hint="Your own site. Staff check it when you ask for the badge."
                                error={errors.website}
                            />
                            <p className="m-0 text-xs text-subtle">
                                You can own up to {max_owned} pages. Posts you make as the page show the page's name,
                                not yours.
                            </p>
                            <Button
                                type="submit"
                                variant="primary"
                                disabled={processing}
                                className="justify-self-start"
                            >
                                Make the page
                            </Button>
                        </>
                    )}
                </Form>
            </div>
        </AppLayout>
    );
}

/** Studio, creator or fan group, as radio cards with what each is for. */
export function PageKindPicker({ value = 'creator', error }: { value?: PageKind; error?: string }) {
    return (
        <fieldset className="m-0 grid gap-2 border-0 p-0">
            <legend className="k-label mb-1.5">What kind of page</legend>
            <div className="grid gap-2 sm:grid-cols-3">
                {PAGE_KINDS.map((option) => (
                    <label
                        key={option.value}
                        className="k-card grid cursor-pointer content-start gap-1 p-3 has-[:checked]:border-accent"
                    >
                        <span className="flex items-center gap-2 text-sm font-medium">
                            <input
                                type="radio"
                                name="kind"
                                value={option.value}
                                defaultChecked={option.value === value}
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
