<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ArrowDown, ArrowUp, ExternalLink, FolderTree, Pencil, Plus, Trash2 } from '@lucide/vue';
import { ref, watch } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import ConfirmDialog from '@/components/ConfirmDialog.vue';
import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import RowLink from '@/components/RowLink.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { DataTableColumn } from '@/types';

defineOptions({ layout: AdminLayout });

interface CategoryRow {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    icon: string | null;
    image_url: string | null;
    is_visible: boolean;
    products_count: number;
}

const props = defineProps<{ categories: CategoryRow[] }>();

// The storefront lists categories in this order, so the table is never sorted or filtered.
const columns: DataTableColumn<CategoryRow>[] = [
    { key: 'order', label: 'Order' },
    { key: 'name', label: 'Category', grow: true },
    { key: 'products', label: 'Products', align: 'end', hideBelow: 'md' },
    { key: 'status', label: 'Status', hideBelow: 'sm' },
    { key: 'actions', label: 'Actions', srOnly: true, align: 'end' },
];

const rows = ref<CategoryRow[]>([...props.categories]);
watch(
    () => props.categories,
    (categories) => (rows.value = [...categories]),
);

function move(index: number, offset: -1 | 1) {
    const target = index + offset;
    const reordered = [...rows.value];
    [reordered[index], reordered[target]] = [reordered[target], reordered[index]];
    rows.value = reordered;

    router.put('/admin/category-order', { ids: reordered.map((row) => row.id) }, { preserveScroll: true });
}

function destroy(category: CategoryRow) {
    router.delete(`/admin/categories/${category.id}`, { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Categories" description="Group products by game. The storefront lists them in this order.">
        <template #actions>
            <Button as-child>
                <Link href="/admin/categories/create"><Plus /> New category</Link>
            </Button>
        </template>
    </PageHeader>

    <DataTable :rows="rows" :columns="columns" :row-key="(category) => category.id" :noun="['category', 'categories']">
        <template #cell-order="{ row: category, index }">
            <div class="relative z-10 flex gap-0.5">
                <Button
                    variant="ghost"
                    size="icon-xs"
                    :disabled="index === 0"
                    :aria-label="`Move ${category.name} up`"
                    @click="move(index, -1)"
                >
                    <ArrowUp />
                </Button>
                <Button
                    variant="ghost"
                    size="icon-xs"
                    :disabled="index === rows.length - 1"
                    :aria-label="`Move ${category.name} down`"
                    @click="move(index, 1)"
                >
                    <ArrowDown />
                </Button>
            </div>
        </template>
        <template #cell-name="{ row: category }">
            <div class="flex items-center gap-3">
                <CategoryIcon :icon="category.icon" class="size-9 shrink-0" />
                <div class="min-w-0">
                    <RowLink :href="`/admin/categories/${category.id}/edit`">{{ category.name }}</RowLink>
                    <p class="font-mono text-xs text-muted-foreground">/store/{{ category.slug }}</p>
                </div>
            </div>
        </template>
        <template #cell-products="{ row: category }">
            <span class="tabular-nums">{{ category.products_count }}</span>
        </template>
        <template #cell-status="{ row: category }">
            <Badge :variant="category.is_visible ? 'secondary' : 'outline'">
                {{ category.is_visible ? 'Visible' : 'Hidden' }}
            </Badge>
        </template>
        <template #cell-actions="{ row: category }">
            <div class="relative z-10 flex justify-end gap-1">
                <Button variant="ghost" size="icon-sm" class="hidden sm:inline-flex" as-child>
                    <Link :href="`/store/${category.slug}`" :aria-label="`Preview ${category.name}`">
                        <ExternalLink />
                    </Link>
                </Button>
                <Button variant="ghost" size="icon-sm" class="hidden sm:inline-flex" as-child>
                    <Link :href="`/admin/categories/${category.id}/edit`" :aria-label="`Edit ${category.name}`">
                        <Pencil />
                    </Link>
                </Button>
                <ConfirmDialog
                    :title="`Delete ${category.name}?`"
                    description="The category is removed from the store. Categories that still have products can't be deleted."
                    @confirm="destroy(category)"
                >
                    <Button variant="ghost" size="icon-sm" :aria-label="`Delete ${category.name}`">
                        <Trash2 />
                    </Button>
                </ConfirmDialog>
            </div>
        </template>

        <template #empty>
            <EmptyState
                :icon="FolderTree"
                title="No categories yet"
                description="Create a category such as Minecraft to start building your store."
            >
                <Button as-child>
                    <Link href="/admin/categories/create"><Plus /> New category</Link>
                </Button>
            </EmptyState>
        </template>
    </DataTable>
</template>
