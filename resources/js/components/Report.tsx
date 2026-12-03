import { router } from '@inertiajs/react';
import { ReportSheet } from '@koma/ui';
import type { ReportTarget, SendReport } from '@koma/ui';
import { useState } from 'react';
import type { ReactNode } from 'react';

/** Posts a report and stays on the page; the flash line says it was received. */
export const sendReport: SendReport = (payload, { onSuccess, onError, onFinish }) =>
    router.post(
        '/reports',
        { ...payload },
        { preserveScroll: true, preserveState: true, onSuccess, onError, onFinish },
    );

/**
 * Wraps whatever opens the report sheet, so a post, a comment and a profile menu each bring their
 * own button and share the sheet.
 */
export function Reporting({ target, children }: { target: ReportTarget; children: (open: () => void) => ReactNode }) {
    const [open, setOpen] = useState(false);

    return (
        <>
            {children(() => setOpen(true))}
            <ReportSheet open={open} onClose={() => setOpen(false)} target={target} send={sendReport} />
        </>
    );
}
