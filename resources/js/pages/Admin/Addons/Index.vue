<script setup lang="ts">
import { Blocks } from '@lucide/vue';

import { formatCredits } from '@/lib/credits';
import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ addons: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'resource', label: 'Resource' },
    { key: 'amount', label: 'Per unit' },
    { key: 'price_per_month', label: 'Price / month', format: (value) => formatCredits(Number(value ?? 0)) },
    { key: 'is_active', label: 'Active' },
];
</script>

<template>
    <PageHeader title="Addons" description="Upsells like extra backup slots, ports or memory." />

    <AdminTable
        :rows="addons"
        :columns="columns"
        :empty-icon="Blocks"
        empty-title="No addons yet"
        empty-description="Addons let customers add extra resources to a plan."
    />
</template>
