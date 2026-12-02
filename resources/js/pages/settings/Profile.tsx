import { Head } from '@inertiajs/react';

import ProfileForm from '@/components/ProfileForm';
import SettingsLayout from '@/layouts/SettingsLayout';
import type { Profile as ProfileData } from '@/types';

export default function Profile({ profile }: { profile: ProfileData }) {
    return (
        <SettingsLayout>
            <Head title="Profile settings" />
            <ProfileForm profile={profile} action="/settings/profile" submitLabel="Save profile" />
        </SettingsLayout>
    );
}
