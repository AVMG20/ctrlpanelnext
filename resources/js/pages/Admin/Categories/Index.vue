<script setup lang="ts">
import { FolderTree } from '@lucide/vue';

import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ categories: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'slug', label: 'Slug' },
    { key: 'sort_order', label: 'Order' },
    { key: 'is_visible', label: 'Visible' },
];
</script>

<template>
    <PageHeader title="Categories" description="Group products by game on your storefront." />

    <AdminTable
        :rows="categories"
        :columns="columns"
        :empty-icon="FolderTree"
        empty-title="No categories yet"
        empty-description="Create a category such as Minecraft to start building your store."
    />
</template>
