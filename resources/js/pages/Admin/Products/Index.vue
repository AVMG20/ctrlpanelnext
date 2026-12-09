<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ExternalLink, Package, Pencil, Plus, Star, Trash2 } from '@lucide/vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';

defineOptions({ layout: AdminLayout });

interface ProductRow {
    id: number;
    name: string;
    slug: string;
    category: string;
    category_slug: string;
    game: string;
    price_per_month_formatted: string;
    is_visible: boolean;
    is_featured: boolean;
    stock: number | null;
}

defineProps<{ products: ProductRow[] }>();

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

    <div v-if="products.length > 0" class="overflow-hidden rounded-lg border bg-card">
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead>Product</TableHead>
                    <TableHead class="hidden md:table-cell">Category</TableHead>
                    <TableHead class="text-right">Price / month</TableHead>
                    <TableHead class="hidden sm:table-cell">Stock</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="product in products" :key="product.id">
                    <TableCell>
                        <Link :href="`/admin/products/${product.id}/edit`" class="block">
                            <span class="flex items-center gap-1.5 font-medium">
                                {{ product.name }}
                                <Star
                                    v-if="product.is_featured"
                                    class="size-3.5 fill-primary text-primary"
                                    aria-label="Featured"
                                />
                            </span>
                            <span class="text-xs text-muted-foreground">{{ product.game }}</span>
                        </Link>
                    </TableCell>
                    <TableCell class="hidden md:table-cell">{{ product.category }}</TableCell>
                    <TableCell class="text-right tabular-nums">{{ product.price_per_month_formatted }}</TableCell>
                    <TableCell class="hidden tabular-nums sm:table-cell">
                        {{ product.stock === null ? 'Unlimited' : product.stock }}
                    </TableCell>
                    <TableCell>
                        <Badge :variant="product.is_visible ? 'secondary' : 'outline'">
                            {{ product.is_visible ? 'Visible' : 'Hidden' }}
                        </Badge>
                    </TableCell>
                    <TableCell>
                        <div class="flex justify-end gap-1">
                            <Button variant="ghost" size="icon-sm" as-child>
                                <Link
                                    :href="`/store/${product.category_slug}/${product.slug}`"
                                    :aria-label="`Preview ${product.name}`"
                                >
                                    <ExternalLink />
                                </Link>
                            </Button>
                            <Button variant="ghost" size="icon-sm" as-child>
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
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
    <EmptyState
        v-else
        :icon="Package"
        title="No products yet"
        description="Add a product to a category to make it orderable."
    >
        <Button as-child>
            <Link href="/admin/products/create"><Plus /> New product</Link>
        </Button>
    </EmptyState>
</template>
