<script setup lang="ts">
import { Users } from '@lucide/vue';

import { formatCredits } from '@/lib/credits';
import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ users: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'email', label: 'Email' },
    { key: 'is_admin', label: 'Admin' },
    { key: 'balance', label: 'Balance', format: (value) => formatCredits(Number(value ?? 0)) },
];
</script>

<template>
    <PageHeader title="Users" description="Customers and administrators with an account." />

    <AdminTable
        :rows="users"
        :columns="columns"
        :empty-icon="Users"
        empty-title="No users yet"
        empty-description="People who register on your store will appear here."
    />
</template>
