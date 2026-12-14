<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Copy, ExternalLink, Package, Pencil, Plus, Star, Trash2 } from '@lucide/vue';
import { computed, ref } from 'vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import RowLink from '@/components/RowLink.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { Credits, DataTableColumn } from '@/types';

defineOptions({ layout: AdminLayout });

interface ProductRow {
    id: number;
    name: string;
    slug: string;
    category: string;
    category_slug: string;
    game: string;
    memory_mb: number;
    cpu_percent: number;
    disk_mb: number;
    price_per_month: Credits;
    price_per_month_formatted: string;
    is_visible: boolean;
    is_featured: boolean;
    stock: number | null;
}

const props = defineProps<{ products: ProductRow[] }>();

const columns: DataTableColumn<ProductRow>[] = [
    { key: 'name', label: 'Product', grow: true, sort: (product) => product.name },
    { key: 'resources', label: 'Resources', hideBelow: 'lg' },
    { key: 'price', label: 'Price / month', align: 'end', sort: (product) => product.price_per_month },
    { key: 'stock', label: 'Stock', align: 'end', hideBelow: 'md', sort: (product) => product.stock },
    { key: 'status', label: 'Status', hideBelow: 'sm' },
    { key: 'actions', label: 'Actions', srOnly: true, align: 'end' },
];

const categories = computed(() => [
    ...new Map(props.products.map((product) => [product.category_slug, product.category])).entries(),
]);

const category = ref('all');
const visibility = ref('all');

function matches(product: ProductRow, query: string) {
    return [product.name, product.slug, product.game, product.category].some((text) =>
        text.toLowerCase().includes(query),
    );
}

function filter(product: ProductRow) {
    return (
        (category.value === 'all' || product.category_slug === category.value) &&
        (visibility.value === 'all' || product.is_visible === (visibility.value === 'visible'))
    );
}

function clearFilters() {
    category.value = 'all';
    visibility.value = 'all';
}

function copy(product: ProductRow) {
    router.post(`/admin/products/${product.id}/copies`);
}

function destroy(product: ProductRow) {
    router.delete(`/admin/products/${product.id}`, { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Products" description="Plans customers can order, with their resources and prices.">
        <template #actions>
            <Button as-child>
                <Link href="/admin/products/create"><Plus /> New product</Link>
            </Button>
        </template>
    </PageHeader>

    <DataTable
        :rows="products"
        :columns="columns"
        :row-key="(product) => product.id"
        :noun="['product', 'products']"
        :matches="matches"
        search-placeholder="Search products"
        :filter="filter"
        :filters-active="category !== 'all' || visibility !== 'all'"
        @clear="clearFilters"
    >
        <template #filters>
            <Select v-model="category">
                <SelectTrigger size="sm" class="w-40" aria-label="Category">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="all">All categories</SelectItem>
                    <SelectItem v-for="[slug, name] in categories" :key="slug" :value="slug">{{ name }}</SelectItem>
                </SelectContent>
            </Select>
            <Select v-model="visibility">
                <SelectTrigger size="sm" class="w-32" aria-label="Visibility">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="all">Any status</SelectItem>
                    <SelectItem value="visible">Visible</SelectItem>
                    <SelectItem value="hidden">Hidden</SelectItem>
                </SelectContent>
            </Select>
        </template>

        <template #cell-name="{ row: product }">
            <div class="flex items-center gap-1.5">
                <RowLink :href="`/admin/products/${product.id}/edit`">{{ product.name }}</RowLink>
                <Star
                    v-if="product.is_featured"
                    class="size-3.5 shrink-0 fill-primary text-primary"
                    aria-label="Featured"
                />
            </div>
            <p class="text-xs text-muted-foreground">
                {{ product.category === product.game ? product.game : `${product.category} · ${product.game}` }}
            </p>
        </template>
        <template #cell-resources="{ row: product }">
            <span class="text-muted-foreground tabular-nums">
                {{ formatMemory(product.memory_mb) }} · {{ formatCpu(product.cpu_percent) }} ·
                {{ formatMemory(product.disk_mb) }}
            </span>
        </template>
        <template #cell-price="{ row: product }">
            <span class="font-semibold tabular-nums">{{ product.price_per_month_formatted }}</span>
        </template>
        <template #cell-stock="{ row: product }">
            <span v-if="product.stock === null" class="text-muted-foreground">Unlimited</span>
            <span v-else :class="['tabular-nums', product.stock === 0 && 'text-destructive']">{{ product.stock }}</span>
        </template>
        <template #cell-status="{ row: product }">
            <Badge :variant="product.is_visible ? 'secondary' : 'outline'">
                {{ product.is_visible ? 'Visible' : 'Hidden' }}
            </Badge>
        </template>
        <template #cell-actions="{ row: product }">
            <div class="relative z-10 flex justify-end gap-1">
                <Button variant="ghost" size="icon-sm" class="hidden sm:inline-flex" as-child>
                    <Link
                        :href="`/store/${product.category_slug}/${product.slug}`"
                        :aria-label="`Preview ${product.name}`"
                    >
                        <ExternalLink />
                    </Link>
                </Button>
                <Button variant="ghost" size="icon-sm" :aria-label="`Copy ${product.name}`" @click="copy(product)">
                    <Copy />
                </Button>
                <Button variant="ghost" size="icon-sm" class="hidden sm:inline-flex" as-child>
                    <Link :href="`/admin/products/${product.id}/edit`" :aria-label="`Edit ${product.name}`">
                        <Pencil />
                    </Link>
                </Button>
                <ConfirmDialog
                    :title="`Delete ${product.name}?`"
                    description="Products that servers were ordered from can't be deleted; hide them instead."
                    @confirm="destroy(product)"
                >
                    <Button variant="ghost" size="icon-sm" :aria-label="`Delete ${product.name}`">
                        <Trash2 />
                    </Button>
                </ConfirmDialog>
            </div>
        </template>

        <template #empty>
            <EmptyState
                :icon="Package"
                title="No products yet"
                description="Add a product to a category to make it orderable."
            >
                <Button as-child>
                    <Link href="/admin/products/create"><Plus /> New product</Link>
                </Button>
            </EmptyState>
        </template>
    </DataTable>
</template>
