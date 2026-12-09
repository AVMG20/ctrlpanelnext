<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Search, ShieldCheck, Users } from '@lucide/vue';
import { useDebounceFn } from '@vueuse/core';
import { ref, watch } from 'vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { Credits, Paginator } from '@/types';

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

const search = ref(props.filters.search);

const submit = useDebounceFn((value: string) => {
    router.get('/admin/users', value ? { search: value } : {}, { preserveState: true, replace: true });
}, 300);

watch(search, (value) => submit(value.trim()));
</script>

<template>
    <PageHeader title="Users" description="Customers and administrators, their balances and servers.">
        <template #actions>
            <div class="relative w-full sm:w-72">
                <Search class="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
                <Input v-model="search" type="search" placeholder="Search name or email" class="pl-8" />
            </div>
        </template>
    </PageHeader>

    <div v-if="users.data.length > 0" class="flex flex-col gap-4">
        <div class="overflow-hidden rounded-lg border bg-card">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Name</TableHead>
                        <TableHead class="hidden md:table-cell">Email</TableHead>
                        <TableHead class="text-right">Balance</TableHead>
                        <TableHead class="hidden text-right sm:table-cell">Servers</TableHead>
                        <TableHead class="hidden lg:table-cell">Role</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="user in users.data" :key="user.id" class="relative">
                        <TableCell>
                            <Link
                                :href="`/admin/users/${user.id}`"
                                class="font-medium after:absolute after:inset-0 hover:text-primary"
                            >
                                {{ user.name }}
                            </Link>
                            <p class="text-xs text-muted-foreground md:hidden">{{ user.email }}</p>
                        </TableCell>
                        <TableCell class="hidden text-muted-foreground md:table-cell">{{ user.email }}</TableCell>
                        <TableCell :class="['text-right tabular-nums', user.balance < 0 ? 'text-destructive' : '']">
                            {{ user.balance_formatted }}
                        </TableCell>
                        <TableCell class="hidden text-right tabular-nums sm:table-cell">
                            {{ user.servers_count }}
                        </TableCell>
                        <TableCell class="hidden lg:table-cell">
                            <Badge v-if="user.is_admin" variant="outline" class="gap-1 border-primary/30 text-primary">
                                <ShieldCheck class="size-3" /> Admin
                            </Badge>
                            <span v-else class="text-sm text-muted-foreground">Customer</span>
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </div>
        <PaginationLinks :links="users.links" />
    </div>
    <EmptyState
        v-else
        :icon="Users"
        :title="filters.search ? 'No users match your search' : 'No users yet'"
        :description="
            filters.search
                ? 'Try a different name or email address.'
                : 'People who register on your store will appear here.'
        "
    />
</template>
