<script setup lang="ts">
import { Check, Copy, Network } from '@lucide/vue';
import { computed, ref } from 'vue';
import { toast } from 'vue-sonner';

import { Button } from '@/components/ui/button';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

type Protocol = 'tcp' | 'udp' | 'tcp_udp';

interface AllocationRow {
    address: string;
    ip: string;
    port: number;
    is_primary: boolean;
    protocol: Protocol;
}

const props = defineProps<{ server: ServerSummary; allocations: AllocationRow[]; port_limit: number }>();

const primary = computed(() => props.allocations.find((allocation) => allocation.is_primary) ?? props.allocations[0]);
const extras = computed(() => props.allocations.filter((allocation) => allocation !== primary.value));
const copied = ref<string | null>(null);
let reset: ReturnType<typeof setTimeout> | undefined;

const protocols: Record<Protocol, string> = { tcp: 'TCP', udp: 'UDP', tcp_udp: 'TCP + UDP' };

async function copy(address: string) {
    try {
        await navigator.clipboard.writeText(address);
        copied.value = address;
        clearTimeout(reset);
        reset = setTimeout(() => (copied.value = null), 2000);
    } catch {
        toast.error('Your browser blocked copying. Select the address and copy it yourself.');
    }
}
</script>

<template>
    <div class="flex flex-col gap-4">
        <div
            v-if="allocations.length === 0"
            class="flex flex-col items-center gap-2 rounded-lg border border-dashed px-6 py-14 text-center"
        >
            <Network class="size-7 text-muted-foreground" aria-hidden="true" />
            <p class="font-medium">No ports yet</p>
            <p class="max-w-sm text-sm text-muted-foreground">
                Your server gets its ports when it’s installed. They show up here, with the address players connect to.
            </p>
        </div>

        <template v-else-if="primary">
            <section class="rounded-lg border bg-card p-4 sm:p-5" aria-labelledby="connect-heading">
                <h2 id="connect-heading" class="text-xs font-medium text-muted-foreground">Connect to your server</h2>
                <div class="mt-2 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                    <p class="font-mono text-xl font-bold tracking-tight break-all tabular-nums sm:text-2xl">
                        {{ primary.address }}
                    </p>
                    <Button variant="outline" size="sm" class="self-start sm:self-auto" @click="copy(primary.address)">
                        <Check v-if="copied === primary.address" class="text-success" />
                        <Copy v-else />
                        {{ copied === primary.address ? 'Copied' : 'Copy address' }}
                    </Button>
                </div>
                <p class="mt-2 text-xs text-muted-foreground">
                    Players add this address in the game’s server list. It uses {{ protocols[primary.protocol] }}.
                </p>
            </section>

            <section aria-labelledby="ports-heading" class="flex flex-col gap-2">
                <div class="flex items-baseline justify-between gap-3">
                    <h2 id="ports-heading" class="text-sm font-semibold">Ports</h2>
                    <p class="text-xs text-muted-foreground tabular-nums">
                        {{ allocations.length }} of {{ port_limit }} included in your plan
                    </p>
                </div>
                <ul class="divide-y overflow-hidden rounded-lg border bg-card">
                    <li
                        v-for="allocation in [primary, ...extras]"
                        :key="allocation.address"
                        class="flex items-center gap-3 px-4 py-2.5 transition-colors hover:bg-muted/30"
                    >
                        <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-2">
                                <span class="font-mono text-sm font-semibold tabular-nums">{{
                                    allocation.address
                                }}</span>
                                <span
                                    v-if="allocation.is_primary"
                                    class="rounded-full border border-primary/30 bg-primary/10 px-2 py-0.5 text-xs font-medium text-primary"
                                >
                                    Primary
                                </span>
                            </div>
                            <p class="mt-0.5 text-xs text-muted-foreground">
                                {{ protocols[allocation.protocol] }} ·
                                {{
                                    allocation.is_primary
                                        ? 'The game listens here'
                                        : 'Free for plugins, like voice chat or maps'
                                }}
                            </p>
                        </div>
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            class="text-muted-foreground"
                            :aria-label="`Copy ${allocation.address}`"
                            @click="copy(allocation.address)"
                        >
                            <Check v-if="copied === allocation.address" class="text-success" />
                            <Copy v-else />
                        </Button>
                    </li>
                </ul>
                <p class="text-xs text-muted-foreground">
                    Extra ports are opened on the same port number inside the server, so a plugin uses the number shown
                    here. Your plan’s ports are reserved when the server is installed.
                </p>
            </section>
        </template>
    </div>
</template>
