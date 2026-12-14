<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Server } from '@lucide/vue';
import { computed, ref } from 'vue';

import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import RowLink from '@/components/RowLink.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatDate } from '@/lib/dates';
import type { Credits, DataTableColumn, ServerStatus } from '@/types';

defineOptions({ layout: AdminLayout });

interface ServerRow {
    uuid: string;
    name: string;
    game: string;
    plan: string | null;
    owner: { id: number; name: string; email: string };
    status: ServerStatus;
    price_per_month: Credits;
    price_per_month_formatted: string;
    created_at: string;
}

const props = defineProps<{ servers: ServerRow[] }>();

const columns: DataTableColumn<ServerRow>[] = [
    { key: 'name', label: 'Server', grow: true, sort: (server) => server.name },
    { key: 'owner', label: 'Owner', hideBelow: 'md', sort: (server) => server.owner.name },
    { key: 'plan', label: 'Plan', hideBelow: 'lg', sort: (server) => server.plan },
    { key: 'status', label: 'Status', sort: (server) => server.status },
    { key: 'price', label: 'Price / month', align: 'end', hideBelow: 'sm', sort: (server) => server.price_per_month },
    { key: 'created_at', label: 'Created', hideBelow: 'xl', sort: (server) => server.created_at },
];

const statusLabels: Record<ServerStatus, string> = {
    installing: 'Installing',
    install_failed: 'Install failed',
    active: 'Active',
    suspended: 'Suspended',
    cancelled: 'Cancelled',
    deleting: 'Deleting',
    terminated: 'Terminated',
};

const statuses = computed(() =>
    (Object.keys(statusLabels) as ServerStatus[]).filter((status) =>
        props.servers.some((server) => server.status === status),
    ),
);

const status = ref('all');

function matches(server: ServerRow, query: string) {
    return [server.name, server.uuid, server.game, server.plan ?? '', server.owner.name, server.owner.email].some(
        (text) => text.toLowerCase().includes(query),
    );
}

function filter(server: ServerRow) {
    return status.value === 'all' || server.status === status.value;
}
</script>

<template>
    <PageHeader title="Servers" description="Every game server across all customers." />

    <DataTable
        :rows="servers"
        :columns="columns"
        :row-key="(server) => server.uuid"
        :noun="['server', 'servers']"
        :matches="matches"
        search-placeholder="Search servers or owners"
        :filter="filter"
        :filters-active="status !== 'all'"
        @clear="status = 'all'"
    >
        <template #filters>
            <Select v-model="status">
                <SelectTrigger size="sm" class="w-36" aria-label="Status">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="all">Any status</SelectItem>
                    <SelectItem v-for="value in statuses" :key="value" :value="value">
                        {{ statusLabels[value] }}
                    </SelectItem>
                </SelectContent>
            </Select>
        </template>

        <template #cell-name="{ row: server }">
            <RowLink :href="`/servers/${server.uuid}`">{{ server.name }}</RowLink>
            <p class="text-xs text-muted-foreground">{{ server.game }}</p>
        </template>
        <template #cell-owner="{ row: server }">
            <Link :href="`/admin/users/${server.owner.id}`" class="relative z-10 block hover:underline">
                {{ server.owner.name }}
            </Link>
            <p class="text-xs text-muted-foreground">{{ server.owner.email }}</p>
        </template>
        <template #cell-plan="{ row: server }">
            <span :class="!server.plan && 'text-muted-foreground'">{{ server.plan ?? 'Deleted plan' }}</span>
        </template>
        <template #cell-status="{ row: server }">
            <ServerStatusBadge :status="server.status" />
        </template>
        <template #cell-price="{ row: server }">
            <span class="font-semibold tabular-nums">{{ server.price_per_month_formatted }}</span>
        </template>
        <template #cell-created_at="{ row: server }">
            <span class="text-muted-foreground tabular-nums">{{ formatDate(server.created_at) }}</span>
        </template>

        <template #empty>
            <EmptyState
                :icon="Server"
                title="No servers yet"
                description="Servers appear here as soon as customers order them."
            />
        </template>
    </DataTable>
</template>
