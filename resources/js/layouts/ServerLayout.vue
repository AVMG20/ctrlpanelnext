<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { Cpu, HardDrive, MemoryStick } from '@lucide/vue';
import { computed } from 'vue';

import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { ServerSummary } from '@/types';

const page = usePage<{ server: ServerSummary }>();
const server = computed(() => page.props.server);

const tabs = computed(() => {
    const base = `/servers/${server.value.uuid}`;

    return [
        { title: 'Console', href: base, exact: true },
        { title: 'Files', href: `${base}/files` },
        { title: 'Backups', href: `${base}/backups` },
        { title: 'Network', href: `${base}/network` },
        { title: 'Startup', href: `${base}/startup` },
        { title: 'Settings', href: `${base}/settings` },
    ];
});

function isCurrent(href: string, exact = false) {
    const path = page.url.split('?')[0];

    return exact ? path === href : path === href || path.startsWith(`${href}/`);
}
</script>

<template>
    <div class="flex flex-col gap-6">
        <div class="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
            <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-3">
                    <h1 class="truncate text-2xl font-semibold tracking-tight">{{ server.name }}</h1>
                    <ServerStatusBadge :status="server.status" />
                </div>
                <p class="mt-1 text-sm text-muted-foreground">{{ server.game }} · {{ server.product }}</p>
            </div>
            <div class="flex flex-wrap gap-2 text-xs">
                <span class="inline-flex items-center gap-1.5 rounded-md border bg-card px-2.5 py-1">
                    <MemoryStick class="size-3.5 text-primary" /> {{ formatMemory(server.memory_mb) }}
                </span>
                <span class="inline-flex items-center gap-1.5 rounded-md border bg-card px-2.5 py-1">
                    <Cpu class="size-3.5 text-primary" /> {{ formatCpu(server.cpu_percent) }}
                </span>
                <span class="inline-flex items-center gap-1.5 rounded-md border bg-card px-2.5 py-1">
                    <HardDrive class="size-3.5 text-primary" /> {{ formatMemory(server.disk_mb) }}
                </span>
            </div>
        </div>

        <nav class="-mb-px flex gap-1 overflow-x-auto border-b">
            <Link
                v-for="tab in tabs"
                :key="tab.href"
                :href="tab.href"
                preserve-scroll
                :class="[
                    'border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap transition-colors',
                    isCurrent(tab.href, tab.exact)
                        ? 'border-primary text-foreground'
                        : 'border-transparent text-muted-foreground hover:text-foreground',
                ]"
            >
                {{ tab.title }}
            </Link>
        </nav>

        <slot />
    </div>
</template>
