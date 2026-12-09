import { formatCpu, formatMemory } from '@/lib/credits';
import type { AddonResource } from '@/types';

export const addonResources: { value: AddonResource; label: string; unit: string }[] = [
    { value: 'memory_mb', label: 'Memory', unit: 'MB' },
    { value: 'disk_mb', label: 'Disk', unit: 'MB' },
    { value: 'cpu_percent', label: 'CPU', unit: '% of a core' },
    { value: 'ports', label: 'Ports', unit: 'ports' },
    { value: 'backups', label: 'Backup slots', unit: 'slots' },
];

/** What `amount` of an addon's resource adds, such as "+1 GB memory" or "+2 backup slots". */
export function describeAddon(resource: AddonResource, amount: number): string {
    switch (resource) {
        case 'memory_mb':
            return `+${formatMemory(amount)} memory`;
        case 'disk_mb':
            return `+${formatMemory(amount)} storage`;
        case 'cpu_percent':
            return `+${formatCpu(amount)}`;
        case 'ports':
            return `+${amount} ${amount === 1 ? 'port' : 'ports'}`;
        case 'backups':
            return `+${amount} backup ${amount === 1 ? 'slot' : 'slots'}`;
    }
}
