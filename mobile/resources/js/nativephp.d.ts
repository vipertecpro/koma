/**
 * The parts of NativePHP's JavaScript bridge Koma uses, typed from the plugin docs on
 * nativephp.com. package.json maps `#nativephp` to the bridge NativePHP ships in vendor/.
 * Each call opens something native; its answer comes back as an event.
 */
declare module '#nativephp' {
    interface Pending extends PromiseLike<unknown> {}

    interface ScanBuilder extends Pending {
        prompt(text: string): ScanBuilder;
        continuous(on?: boolean): ScanBuilder;
        formats(formats: string[]): ScanBuilder;
        id(id: string): ScanBuilder;
    }

    interface BiometricBuilder extends Pending {
        id(id: string): BiometricBuilder;
    }

    interface PositionBuilder extends Pending {
        fineAccuracy(fine: boolean): PositionBuilder;
    }

    export const Scanner: { scan(): ScanBuilder };
    export const Biometric: { prompt(): BiometricBuilder };
    export const Geolocation: { getCurrentPosition(): PositionBuilder; requestPermissions(): Pending };

    export const Events: {
        Scanner: { CodeScanned: string };
        Biometric: { Completed: string };
        Geolocation: { LocationReceived: string };
    };

    export function On<T>(event: string, handler: (payload: T) => void): void;
    export function Off<T>(event: string, handler: (payload: T) => void): void;
}
