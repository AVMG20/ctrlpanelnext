<script setup lang="ts">
import { Network } from '@lucide/vue';

import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ allocations: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'ip', label: 'IP' },
    { key: 'port', label: 'Port' },
    { key: 'server_id', label: 'Server' },
    { key: 'is_primary', label: 'Primary' },
];
</script>

<template>
    <PageHeader title="Allocations" description="Host IP and port pairs available to game servers." />

    <AdminTable
        :rows="allocations"
        :columns="columns"
        :empty-icon="Network"
        empty-title="No allocations yet"
        empty-description="Allocations are created from the configured port range."
    />
</template>
