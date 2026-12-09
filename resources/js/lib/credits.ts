import type { Credits } from '@/types';

export const UNITS_PER_CREDIT = 1000;
export const HOURS_PER_BILLING_MONTH = 730;

/** Formats integer credit units like the Rust `Credits` display: 12345 → "12.345", -1500 → "-1.500". */
export function formatCredits(units: Credits): string {
    const sign = units < 0 ? '-' : '';
    const absolute = Math.abs(Math.trunc(units));
    const whole = Math.floor(absolute / UNITS_PER_CREDIT);
    const fraction = String(absolute % UNITS_PER_CREDIT).padStart(3, '0');

    return `${sign}${whole}.${fraction}`;
}

export function formatMemory(megabytes: number): string {
    return megabytes >= 1024 ? `${Number((megabytes / 1024).toFixed(1))} GB` : `${megabytes} MB`;
}

export function formatCpu(percent: number): string {
    return `${Number((percent / 100).toFixed(2))} ${percent === 100 ? 'core' : 'cores'}`;
}
