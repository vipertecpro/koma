import { Head } from '@inertiajs/react';

import ProfileForm from '@/components/ProfileForm';
import SettingsLayout, { SettingsSection } from '@/layouts/SettingsLayout';
import type { Profile as ProfileData } from '@/types';

export default function Profile({ profile }: { profile: ProfileData }) {
    return (
        <SettingsLayout>
            <Head title="Profile settings" />
            <SettingsSection title="Public profile" description="Your name, photo and bio, as other fans see them.">
                <ProfileForm profile={profile} action="/settings/profile" submitLabel="Save profile" />
            </SettingsSection>
        </SettingsLayout>
    );
}
