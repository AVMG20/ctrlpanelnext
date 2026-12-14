<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Blocks, Pencil, Plus, Trash2 } from '@lucide/vue';
import { ref } from 'vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import RowLink from '@/components/RowLink.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { describeAddon } from '@/lib/resources';
import type { AddonResource, Credits, DataTableColumn } from '@/types';

defineOptions({ layout: AdminLayout });

interface AddonRow {
    id: number;
    name: string;
    slug: string;
    resource: AddonResource;
    amount: number;
    price_per_month: Credits;
    price_per_month_formatted: string;
    max_quantity: number;
    is_active: boolean;
    products_count: number;
}

defineProps<{ addons: AddonRow[] }>();

const columns: DataTableColumn<AddonRow>[] = [
    { key: 'name', label: 'Addon', grow: true, sort: (addon) => addon.name },
    { key: 'unit', label: 'Per unit', hideBelow: 'md' },
    { key: 'price', label: 'Price / month', align: 'end', sort: (addon) => addon.price_per_month },
    { key: 'products', label: 'Products', align: 'end', hideBelow: 'sm', sort: (addon) => addon.products_count },
    { key: 'status', label: 'Status', hideBelow: 'sm' },
    { key: 'actions', label: 'Actions', srOnly: true, align: 'end' },
];

const status = ref('all');

function matches(addon: AddonRow, query: string) {
    return [addon.name, addon.slug].some((text) => text.toLowerCase().includes(query));
}

function filter(addon: AddonRow) {
    return status.value === 'all' || addon.is_active === (status.value === 'active');
}

function destroy(addon: AddonRow) {
    router.delete(`/admin/addons/${addon.id}`, { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Addons" description="Upsells like extra backup slots, ports or memory, bought per unit.">
        <template #actions>
            <Button as-child>
                <Link href="/admin/addons/create"><Plus /> New addon</Link>
            </Button>
        </template>
    </PageHeader>

    <DataTable
        :rows="addons"
        :columns="columns"
        :row-key="(addon) => addon.id"
        :noun="['addon', 'addons']"
        :matches="matches"
        search-placeholder="Search addons"
        :filter="filter"
        :filters-active="status !== 'all'"
        @clear="status = 'all'"
    >
        <template #filters>
            <Select v-model="status">
                <SelectTrigger size="sm" class="w-32" aria-label="Status">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="all">Any status</SelectItem>
                    <SelectItem value="active">Active</SelectItem>
                    <SelectItem value="inactive">Inactive</SelectItem>
                </SelectContent>
            </Select>
        </template>

        <template #cell-name="{ row: addon }">
            <RowLink :href="`/admin/addons/${addon.id}/edit`">{{ addon.name }}</RowLink>
            <p class="text-xs text-muted-foreground">Up to {{ addon.max_quantity }} per server</p>
        </template>
        <template #cell-unit="{ row: addon }">
            <span class="text-muted-foreground">{{ describeAddon(addon.resource, addon.amount) }}</span>
        </template>
        <template #cell-price="{ row: addon }">
            <span class="font-semibold tabular-nums">{{ addon.price_per_month_formatted }}</span>
        </template>
        <template #cell-products="{ row: addon }">
            <span class="tabular-nums">{{ addon.products_count }}</span>
        </template>
        <template #cell-status="{ row: addon }">
            <Badge :variant="addon.is_active ? 'secondary' : 'outline'">
                {{ addon.is_active ? 'Active' : 'Inactive' }}
            </Badge>
        </template>
        <template #cell-actions="{ row: addon }">
            <div class="relative z-10 flex justify-end gap-1">
                <Button variant="ghost" size="icon-sm" as-child>
                    <Link :href="`/admin/addons/${addon.id}/edit`" :aria-label="`Edit ${addon.name}`">
                        <Pencil />
                    </Link>
                </Button>
                <ConfirmDialog
                    :title="`Delete ${addon.name}?`"
                    description="It's no longer sold. Servers that have it keep it until they're cancelled."
                    @confirm="destroy(addon)"
                >
                    <Button variant="ghost" size="icon-sm" :aria-label="`Delete ${addon.name}`">
                        <Trash2 />
                    </Button>
                </ConfirmDialog>
            </div>
        </template>

        <template #empty>
            <EmptyState
                :icon="Blocks"
                title="No addons yet"
                description="Addons let customers add extra resources to a plan."
            >
                <Button as-child>
                    <Link href="/admin/addons/create"><Plus /> New addon</Link>
                </Button>
            </EmptyState>
        </template>
    </DataTable>
</template>
