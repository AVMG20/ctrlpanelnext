<script setup lang="ts">
import { Server } from '@lucide/vue';

import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ servers: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'uuid', label: 'UUID' },
    { key: 'status', label: 'Status' },
];
</script>

<template>
    <PageHeader title="Servers" description="Every game server across all customers." />

    <AdminTable
        :rows="servers"
        :columns="columns"
        :empty-icon="Server"
        empty-title="No servers yet"
        empty-description="Servers appear here as soon as customers order them."
    />
</template>
