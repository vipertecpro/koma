import { Form, Head } from '@inertiajs/react';
import { Button, Card, Wordmark } from '@koma/ui';
import { useState } from 'react';

import ProfileForm from '@/components/ProfileForm';
import type { Profile } from '@/types';

/** Joining, step two and three: a face and a bio, then what you're into. */
export default function Welcome({ profile, genres }: { profile: Profile; genres: string[] }) {
    const [step, setStep] = useState<'profile' | 'interests'>('profile');
    const number = step === 'profile' ? 2 : 3;

    return (
        <div className="relative isolate min-h-dvh overflow-hidden px-4 pt-[max(32px,env(safe-area-inset-top))] pb-[max(48px,env(safe-area-inset-bottom))] sm:pt-12">
            <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-x-0 top-0 -z-10 h-[520px] bg-[radial-gradient(ellipse_56%_60%_at_50%_0%,var(--k-accent-soft),transparent_72%)]"
            />
            <Head title="Welcome" />

            <main className="mx-auto w-full max-w-[600px]">
                <Wordmark size={20} />

                <div className="mt-10 sm:mt-14">
                    <div className="flex items-center gap-3">
                        <span className="k-eyebrow">
                            Step <span className="k-num">{number}</span> of <span className="k-num">3</span>
                        </span>
                        <span aria-hidden="true" className="flex flex-1 gap-1.5">
                            {[1, 2, 3].map((index) => (
                                <span
                                    key={index}
                                    className={[
                                        'h-1 flex-1 rounded-full transition-colors duration-300',
                                        index <= number ? 'bg-accent' : 'bg-surface-3',
                                    ].join(' ')}
                                />
                            ))}
                        </span>
                    </div>
                    <h1 className="mt-5 mb-0 text-2xl font-semibold tracking-tight sm:text-3xl">
                        {step === 'profile' ? 'Set up your profile' : 'What are you into?'}
                    </h1>
                    <p className="mt-2 mb-0 text-sm text-muted">
                        {step === 'profile'
                            ? 'A face and a few words help other fans find you. You can change all of it later.'
                            : 'Pick up to twelve. They shape who and what Koma suggests.'}
                    </p>
                </div>

                {step === 'profile' ? (
                    <div className="mt-8 grid gap-4">
                        <Card padded={false} className="overflow-hidden shadow-[var(--k-shadow-2)]">
                            <ProfileForm profile={profile} action="/welcome/profile" submitLabel="Save and continue" />
                        </Card>
                        <Button variant="ghost" className="justify-self-center" onClick={() => setStep('interests')}>
                            I'll do this later
                        </Button>
                    </div>
                ) : (
                    <Interests genres={genres} chosen={profile.favourite_genres} />
                )}
            </main>
        </div>
    );
}

function Interests({ genres, chosen }: { genres: string[]; chosen: string[] }) {
    const [selected, setSelected] = useState<string[]>(chosen);
    const toggle = (genre: string) =>
        setSelected((current) =>
            current.includes(genre) ? current.filter((item) => item !== genre) : [...current, genre].slice(0, 12),
        );

    return (
        <Form action="/welcome/interests" method="post" transform={() => ({ genres: selected })} className="mt-8">
            {({ processing }) => (
                <Card padded={false} className="overflow-hidden shadow-[var(--k-shadow-2)]">
                    <div className="p-4 sm:p-6">
                        <div className="flex flex-wrap gap-2" role="group" aria-label="Interests">
                            {genres.map((genre) => (
                                <button
                                    key={genre}
                                    type="button"
                                    aria-pressed={selected.includes(genre)}
                                    onClick={() => toggle(genre)}
                                    className="k-chip h-9 px-3.5 text-sm focus-visible:shadow-[var(--k-focus)] focus-visible:outline-none aria-pressed:border-transparent aria-pressed:bg-fg aria-pressed:text-bg"
                                >
                                    {genre}
                                </button>
                            ))}
                        </div>
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line bg-bg-raised px-4 py-3 sm:px-6">
                        <p className="m-0 text-sm text-subtle" aria-live="polite">
                            <span className="k-num text-fg">{selected.length}</span> of{' '}
                            <span className="k-num">12</span> picked
                        </p>
                        <Button type="submit" variant="primary" disabled={processing} className="ml-auto">
                            {selected.length ? `Finish with ${selected.length} picked` : 'Finish'}
                        </Button>
                    </div>
                </Card>
            )}
        </Form>
    );
}
