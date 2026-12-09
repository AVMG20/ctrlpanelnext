<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ArrowDown, ArrowUp, ExternalLink, FolderTree, Pencil, Plus, Trash2 } from '@lucide/vue';
import { ref, watch } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import ConfirmDialog from '@/components/ConfirmDialog.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';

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

    <div v-if="rows.length > 0" class="overflow-hidden rounded-lg border bg-card">
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead class="w-20">Order</TableHead>
                    <TableHead>Category</TableHead>
                    <TableHead class="hidden md:table-cell">Products</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="(category, index) in rows" :key="category.id">
                    <TableCell>
                        <div class="flex gap-0.5">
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
                    </TableCell>
                    <TableCell>
                        <Link :href="`/admin/categories/${category.id}/edit`" class="flex items-center gap-3">
                            <CategoryIcon :icon="category.icon" :image-url="category.image_url" class="size-9" />
                            <div class="min-w-0">
                                <p class="font-medium">{{ category.name }}</p>
                                <p class="text-xs text-muted-foreground">/store/{{ category.slug }}</p>
                            </div>
                        </Link>
                    </TableCell>
                    <TableCell class="hidden tabular-nums md:table-cell">{{ category.products_count }}</TableCell>
                    <TableCell>
                        <Badge :variant="category.is_visible ? 'secondary' : 'outline'">
                            {{ category.is_visible ? 'Visible' : 'Hidden' }}
                        </Badge>
                    </TableCell>
                    <TableCell>
                        <div class="flex justify-end gap-1">
                            <Button variant="ghost" size="icon-sm" as-child>
                                <Link :href="`/store/${category.slug}`" :aria-label="`Preview ${category.name}`">
                                    <ExternalLink />
                                </Link>
                            </Button>
                            <Button variant="ghost" size="icon-sm" as-child>
                                <Link
                                    :href="`/admin/categories/${category.id}/edit`"
                                    :aria-label="`Edit ${category.name}`"
                                >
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
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
    <EmptyState
        v-else
        :icon="FolderTree"
        title="No categories yet"
        description="Create a category such as Minecraft to start building your store."
    >
        <Button as-child>
            <Link href="/admin/categories/create"><Plus /> New category</Link>
        </Button>
    </EmptyState>
</template>
