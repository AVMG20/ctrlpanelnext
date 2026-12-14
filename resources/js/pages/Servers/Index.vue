<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ChevronRight, ServerOff } from '@lucide/vue';

import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import RowLink from '@/components/RowLink.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Button } from '@/components/ui/button';
import AppLayout from '@/layouts/AppLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { DataTableColumn, ServerSummary } from '@/types';

defineOptions({ layout: AppLayout });

defineProps<{ servers: ServerSummary[] }>();

const columns: DataTableColumn<ServerSummary>[] = [
    { key: 'name', label: 'Server', grow: true },
    { key: 'status', label: 'Status' },
    { key: 'product', label: 'Plan', hideBelow: 'md' },
    { key: 'resources', label: 'Resources', hideBelow: 'lg' },
    { key: 'open', label: 'Open', srOnly: true, align: 'end' },
];
</script>

<template>
    <PageHeader title="Servers" description="Every game server on your account.">
        <template #actions>
            <Button as-child><Link href="/">New server</Link></Button>
        </template>
    </PageHeader>

    <DataTable :rows="servers" :columns="columns" :row-key="(server) => server.uuid" :noun="['server', 'servers']">
        <template #cell-name="{ row: server }">
            <RowLink :href="`/servers/${server.uuid}`">{{ server.name }}</RowLink>
            <p class="text-xs text-muted-foreground">{{ server.game }}</p>
        </template>
        <template #cell-status="{ row: server }">
            <ServerStatusBadge :status="server.status" />
        </template>
        <template #cell-resources="{ row: server }">
            <span class="text-muted-foreground tabular-nums">
                {{ formatMemory(server.memory_mb) }} · {{ formatCpu(server.cpu_percent) }} ·
                {{ formatMemory(server.disk_mb) }}
            </span>
        </template>
        <template #cell-open>
            <ChevronRight class="ml-auto size-4 text-muted-foreground" aria-hidden="true" />
        </template>

        <template #empty>
            <EmptyState
                :icon="ServerOff"
                title="No servers yet"
                description="Servers you order from the store show up here, with their console, files and backups."
            >
                <Button as-child><Link href="/">Browse the store</Link></Button>
            </EmptyState>
        </template>
    </DataTable>
</template>
