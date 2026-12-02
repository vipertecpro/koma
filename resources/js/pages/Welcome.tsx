import { Form, Head } from '@inertiajs/react';
import { Button, Panel, Sfx, Wordmark } from '@koma/ui';
import { useState } from 'react';

import ProfileForm from '@/components/ProfileForm';
import type { Profile } from '@/types';

/** Joining, step two and three: a face and a bio, then what you're into. */
export default function Welcome({ profile, genres }: { profile: Profile; genres: string[] }) {
    const [step, setStep] = useState<'profile' | 'interests'>('profile');

    return (
        <div className="mx-auto max-w-2xl px-[max(16px,env(safe-area-inset-left))] py-8">
            <Head title="Welcome" />
            <Wordmark size={24} />
            <p className="mt-8 font-dot text-sm text-pencil">STEP {step === 'profile' ? 2 : 3} OF 3</p>
            <h1 className="mt-1 font-display text-[clamp(32px,5vw,48px)] leading-tight">
                {step === 'profile' ? 'Draw your cover page' : 'What are you into?'}
            </h1>

            {step === 'profile' ? (
                <div className="mt-6 grid gap-4">
                    <ProfileForm profile={profile} action="/welcome/profile" submitLabel="Save and continue" />
                    <button
                        type="button"
                        className="text-left text-sm text-pencil underline"
                        onClick={() => setStep('interests')}
                    >
                        I'll do this later
                    </button>
                </div>
            ) : (
                <Interests genres={genres} chosen={profile.favourite_genres} />
            )}

            <Panel tone="light" className="mt-10 grid place-items-center p-6">
                <Sfx size={36} tilt={-6}>
                    ワクワク
                </Sfx>
            </Panel>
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
        <Form
            action="/welcome/interests"
            method="post"
            transform={() => ({ genres: selected })}
            className="mt-6 grid gap-6"
        >
            {({ processing }) => (
                <>
                    <p className="text-pencil">Pick up to twelve. They shape who and what Koma suggests.</p>
                    <div className="flex flex-wrap gap-2" role="group" aria-label="Interests">
                        {genres.map((genre) => (
                            <button
                                key={genre}
                                type="button"
                                aria-pressed={selected.includes(genre)}
                                onClick={() => toggle(genre)}
                                className="k-chip min-h-11 cursor-pointer px-4 text-sm aria-pressed:bg-marker aria-pressed:text-on-marker"
                            >
                                {genre}
                            </button>
                        ))}
                    </div>
                    <Button type="submit" variant="spot" disabled={processing}>
                        {selected.length ? `Finish with ${selected.length} picked` : 'Finish'}
                    </Button>
                </>
            )}
        </Form>
    );
}
