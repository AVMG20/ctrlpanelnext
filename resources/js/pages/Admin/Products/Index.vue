<script setup lang="ts">
import { Package } from '@lucide/vue';

import { formatCredits } from '@/lib/credits';
import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ products: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'slug', label: 'Slug' },
    { key: 'price_per_month', label: 'Price / month', format: (value) => formatCredits(Number(value ?? 0)) },
    { key: 'is_visible', label: 'Visible' },
];
</script>

<template>
    <PageHeader title="Products" description="Plans customers can order, with their resources and prices." />

    <AdminTable
        :rows="products"
        :columns="columns"
        :empty-icon="Package"
        empty-title="No products yet"
        empty-description="Add a product to a category to make it orderable."
    />
</template>
