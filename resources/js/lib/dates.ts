/** Formats an RFC 3339 timestamp from the backend for display, like "Dec 9, 2026, 14:30". */
export function formatDateTime(value: string): string {
    return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

/** Formats an RFC 3339 timestamp as a date only, like "Dec 9, 2026". */
export function formatDate(value: string): string {
    return new Date(value).toLocaleDateString(undefined, { dateStyle: 'medium' });
}

/** A compact relative time such as "5m ago" or "in 3h". */
export function formatRelative(value: string, now: number = Date.now()): string {
    const seconds = Math.round((new Date(value).getTime() - now) / 1000);
    const abs = Math.abs(seconds);

    if (abs < 60) {
        return 'just now';
    }

    const span =
        abs < 3600
            ? `${Math.floor(abs / 60)}m`
            : abs < 86_400
              ? `${Math.floor(abs / 3600)}h`
              : `${Math.floor(abs / 86_400)}d`;

    return seconds < 0 ? `${span} ago` : `in ${span}`;
}
