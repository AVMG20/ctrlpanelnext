<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Blocks, Pencil, Plus, Trash2 } from '@lucide/vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { describeAddon } from '@/lib/resources';
import type { AddonResource } from '@/types';

defineOptions({ layout: AdminLayout });

interface AddonRow {
    id: number;
    name: string;
    slug: string;
    resource: AddonResource;
    amount: number;
    price_per_month_formatted: string;
    max_quantity: number;
    is_active: boolean;
    products_count: number;
}

defineProps<{ addons: AddonRow[] }>();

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

    <div v-if="addons.length > 0" class="overflow-hidden rounded-lg border bg-card">
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead>Addon</TableHead>
                    <TableHead class="hidden md:table-cell">Per unit</TableHead>
                    <TableHead class="text-right">Price / month</TableHead>
                    <TableHead class="hidden sm:table-cell">Products</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="addon in addons" :key="addon.id">
                    <TableCell>
                        <Link :href="`/admin/addons/${addon.id}/edit`" class="block">
                            <span class="block font-medium">{{ addon.name }}</span>
                            <span class="text-xs text-muted-foreground">Up to {{ addon.max_quantity }} per server</span>
                        </Link>
                    </TableCell>
                    <TableCell class="hidden md:table-cell">{{
                        describeAddon(addon.resource, addon.amount)
                    }}</TableCell>
                    <TableCell class="text-right tabular-nums">{{ addon.price_per_month_formatted }}</TableCell>
                    <TableCell class="hidden tabular-nums sm:table-cell">{{ addon.products_count }}</TableCell>
                    <TableCell>
                        <Badge :variant="addon.is_active ? 'secondary' : 'outline'">
                            {{ addon.is_active ? 'Active' : 'Inactive' }}
                        </Badge>
                    </TableCell>
                    <TableCell>
                        <div class="flex justify-end gap-1">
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
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
    <EmptyState
        v-else
        :icon="Blocks"
        title="No addons yet"
        description="Addons let customers add extra resources to a plan."
    >
        <Button as-child>
            <Link href="/admin/addons/create"><Plus /> New addon</Link>
        </Button>
    </EmptyState>
</template>
