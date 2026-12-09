import type { AddonResource } from '@/types';

export const addonResources: { value: AddonResource; label: string; unit: string }[] = [
    { value: 'ports', label: 'Ports', unit: 'ports' },
    { value: 'backups', label: 'Backup slots', unit: 'slots' },
];

/** What `amount` of an addon's resource adds, such as "+1 port" or "+2 backup slots". */
export function describeAddon(resource: AddonResource, amount: number): string {
    switch (resource) {
        case 'ports':
            return `+${amount} ${amount === 1 ? 'port' : 'ports'}`;
        case 'backups':
            return `+${amount} backup ${amount === 1 ? 'slot' : 'slots'}`;
    }
}
