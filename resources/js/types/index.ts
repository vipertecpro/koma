/** Props every page receives from HandleInertiaRequests::share. */
export interface SharedProps {
    name: string;
    version: string;
    repository: string;
    status: string | null;
    [key: string]: unknown;
}
