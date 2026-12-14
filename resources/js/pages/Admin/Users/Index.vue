<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ShieldCheck, Users } from '@lucide/vue';
import { useDebounceFn } from '@vueuse/core';
import { ref, watch } from 'vue';

import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import RowLink from '@/components/RowLink.vue';
import { Badge } from '@/components/ui/badge';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatDate } from '@/lib/dates';
import type { Credits, DataTableColumn, Paginator } from '@/types';

defineOptions({ layout: AdminLayout });

interface UserRow {
    id: number;
    name: string;
    email: string;
    is_admin: boolean;
    balance: Credits;
    balance_formatted: string;
    servers_count: number;
    created_at: string;
}

const props = defineProps<{ users: Paginator<UserRow>; filters: { search: string } }>();

// Rows are one page of a server-side search, so sorting them client-side would mislead.
const columns: DataTableColumn<UserRow>[] = [
    { key: 'name', label: 'User', grow: true },
    { key: 'role', label: 'Role', hideBelow: 'lg' },
    { key: 'servers_count', label: 'Servers', align: 'end', hideBelow: 'sm' },
    { key: 'balance', label: 'Balance', align: 'end' },
    { key: 'created_at', label: 'Joined', hideBelow: 'md' },
];

const search = ref(props.filters.search);

const submit = useDebounceFn((value: string) => {
    router.get('/admin/users', value ? { search: value } : {}, { preserveState: true, replace: true });
}, 300);

watch(search, (value) => submit(value.trim()));
</script>

<template>
    <PageHeader title="Users" description="Customers and administrators, their balances and servers." />

    <div class="flex flex-col gap-4">
        <DataTable
            v-model:query="search"
            :rows="users.data"
            :columns="columns"
            :row-key="(user) => user.id"
            :noun="['user', 'users']"
            server-search
            search-placeholder="Search name or email"
            :total="users.total"
        >
            <template #cell-name="{ row: user }">
                <RowLink :href="`/admin/users/${user.id}`">{{ user.name }}</RowLink>
                <p class="text-xs text-muted-foreground">{{ user.email }}</p>
            </template>
            <template #cell-role="{ row: user }">
                <Badge v-if="user.is_admin" variant="outline" class="gap-1 border-primary/30 text-primary">
                    <ShieldCheck class="size-3" /> Admin
                </Badge>
                <span v-else class="text-muted-foreground">Customer</span>
            </template>
            <template #cell-servers_count="{ row: user }">
                <span class="tabular-nums">{{ user.servers_count }}</span>
            </template>
            <template #cell-balance="{ row: user }">
                <span :class="['font-semibold tabular-nums', user.balance < 0 && 'text-destructive']">
                    {{ user.balance_formatted }}
                </span>
            </template>
            <template #cell-created_at="{ row: user }">
                <span class="text-muted-foreground tabular-nums">{{ formatDate(user.created_at) }}</span>
            </template>

            <template #empty>
                <EmptyState
                    :icon="Users"
                    title="No users yet"
                    description="People who register on your store will appear here."
                />
            </template>
        </DataTable>
        <PaginationLinks :links="users.links" />
    </div>
</template>
