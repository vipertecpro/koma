import { useEffect, useRef } from 'react';

/**
 * The phone's own abilities, through NativePHP's bridge: the scanner, Face ID / fingerprint, and
 * where the phone is. A call opens the native screen; the answer arrives later as an event, so a
 * screen listens with useNativeEvent and calls the matching open function.
 *
 * The bridge only answers inside the app (the shared `native` prop). It is loaded on first use,
 * so a desktop browser never runs it.
 */
type Bridge = typeof import('#nativephp');
type EventName = (events: Bridge['Events']) => string;

function bridge(): Promise<Bridge> {
    return import('#nativephp');
}

export interface Scanned {
    data: string;
    format?: string;
    id?: string | null;
}

export interface Fix {
    success: boolean;
    latitude?: number;
    longitude?: number;
    accuracy?: number;
    error?: string;
}

/** Calls `handler` with every payload of a native event while the screen is open. */
export function useNativeEvent<T>(name: EventName, handler: (payload: T) => void, enabled = true): void {
    const latest = useRef(handler);
    latest.current = handler;

    useEffect(() => {
        if (!enabled) {
            return;
        }

        let off: (() => void) | null = null;
        let gone = false;

        void bridge().then((native) => {
            if (gone) {
                return;
            }
            const event = name(native.Events);
            const listener = (payload: T) => latest.current(payload);
            native.On<T>(event, listener);
            off = () => native.Off<T>(event, listener);
        });

        return () => {
            gone = true;
            off?.();
        };
        // `name` picks a constant; the listener reads the latest handler through the ref.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [enabled]);
}

export const CODE_SCANNED: EventName = (events) => events.Scanner.CodeScanned;
export const BIOMETRIC_DONE: EventName = (events) => events.Biometric.Completed;
export const LOCATION_RECEIVED: EventName = (events) => events.Geolocation.LocationReceived;

/** Opens the QR scanner. The code arrives as CODE_SCANNED with this `id`. */
export async function openScanner(id: string, prompt: string): Promise<void> {
    const { Scanner } = await bridge();
    await Scanner.scan().prompt(prompt).formats(['qr']).id(id);
}

/** Asks for the face or fingerprint (the passcode as the fallback). The answer is BIOMETRIC_DONE. */
export async function askBiometric(id: string): Promise<void> {
    const { Biometric } = await bridge();
    await Biometric.prompt().id(id);
}

/** Asks the phone where it is, by GPS. The fix arrives as LOCATION_RECEIVED. */
export async function askPosition(): Promise<void> {
    const { Geolocation } = await bridge();
    await Geolocation.getCurrentPosition().fineAccuracy(true);
}

/** Metres between two points on the Earth (haversine). */
export function distance(from: { latitude: number; longitude: number }, to: { latitude: number; longitude: number }) {
    const radians = (degrees: number) => (degrees * Math.PI) / 180;
    const dLat = radians(to.latitude - from.latitude);
    const dLon = radians(to.longitude - from.longitude);
    const a =
        Math.sin(dLat / 2) ** 2 +
        Math.cos(radians(from.latitude)) * Math.cos(radians(to.latitude)) * Math.sin(dLon / 2) ** 2;

    return 2 * 6_371_000 * Math.asin(Math.sqrt(a));
}

/** "850 m", "3.2 km", "9,120 km". */
export function formatDistance(metres: number): string {
    if (metres < 1000) {
        return `${Math.round(metres / 10) * 10} m`;
    }
    const km = metres / 1000;

    return km < 100 ? `${km.toFixed(1)} km` : `${Math.round(km).toLocaleString('en')} km`;
}
