<script setup lang="ts" generic="T">
import { ArrowDown, ArrowUp, ChevronsUpDown, Search, SearchX } from '@lucide/vue';
import { computed, ref, useSlots } from 'vue';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { cn } from '@/lib/utils';
import type { DataTableColumn } from '@/types';

const props = withDefaults(
    defineProps<{
        rows: T[];
        columns: DataTableColumn<T>[];
        rowKey: (row: T) => string | number;
        /** Singular and plural nouns for the result count, e.g. `['product', 'products']`. */
        noun: [string, string];
        /** Filters rows client-side by the search query. */
        matches?: (row: T, query: string) => boolean;
        /** Shows the search box for a query the server filters by (bind `v-model:query`). */
        serverSearch?: boolean;
        searchPlaceholder?: string;
        /** Filters rows client-side by the toolbar's own filters. */
        filter?: (row: T) => boolean;
        filtersActive?: boolean;
        /** The number of rows across every page, when the server paginates. */
        total?: number;
    }>(),
    { searchPlaceholder: 'Search', total: undefined },
);

const emit = defineEmits<{ clear: [] }>();

const query = defineModel<string>('query', { default: '' });

defineSlots<
    {
        [key: `cell-${string}`]: (props: { row: T; index: number }) => unknown;
    } & {
        filters?: () => unknown;
        empty?: () => unknown;
    }
>();

const slots = useSlots();

const hideBelow: Record<NonNullable<DataTableColumn<T>['hideBelow']>, string> = {
    sm: 'hidden sm:table-cell',
    md: 'hidden md:table-cell',
    lg: 'hidden lg:table-cell',
    xl: 'hidden xl:table-cell',
};

const sort = ref<{ key: string; direction: 'asc' | 'desc' } | null>(null);

const searchable = computed(() => props.matches !== undefined || props.serverSearch);
const narrowed = computed(() => query.value.trim() !== '' || props.filtersActive);
const hasToolbar = computed(() => searchable.value || slots.filters !== undefined);

const visible = computed(() => {
    const needle = query.value.trim().toLowerCase();
    let rows = props.rows.filter(
        (row) => (!props.filter || props.filter(row)) && (!needle || !props.matches || props.matches(row, needle)),
    );

    const column = sort.value && props.columns.find((candidate) => candidate.key === sort.value?.key);
    if (sort.value && column?.sort) {
        const value = column.sort;
        const direction = sort.value.direction === 'asc' ? 1 : -1;
        rows = [...rows].sort((a, b) => compare(value(a), value(b)) * direction);
    }

    return rows;
});

const count = computed(() => {
    const total = props.total ?? props.rows.length;
    const noun = total === 1 ? props.noun[0] : props.noun[1];

    return visible.value.length === total ? `${total} ${noun}` : `Showing ${visible.value.length} of ${total} ${noun}`;
});

function compare(a: string | number | null, b: string | number | null): number {
    if (a === b) return 0;
    if (a === null) return 1;
    if (b === null) return -1;
    if (typeof a === 'number' && typeof b === 'number') return a - b;

    return String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: 'base' });
}

function toggleSort(key: string) {
    if (sort.value?.key !== key) {
        sort.value = { key, direction: 'asc' };
    } else if (sort.value.direction === 'asc') {
        sort.value = { key, direction: 'desc' };
    } else {
        sort.value = null;
    }
}

function ariaSort(column: DataTableColumn<T>) {
    if (!column.sort) return undefined;
    if (sort.value?.key !== column.key) return 'none';

    return sort.value.direction === 'asc' ? 'ascending' : 'descending';
}

function columnClass(column: DataTableColumn<T>) {
    return cn(
        column.grow ? 'w-full min-w-40 whitespace-normal' : 'w-px',
        column.align === 'end' && 'text-right',
        column.hideBelow && hideBelow[column.hideBelow],
        column.class,
    );
}

function display(row: T, key: string): string {
    const value = (row as Record<string, unknown>)[key];

    return value === null || value === undefined || value === '' ? '—' : String(value);
}

function clear() {
    query.value = '';
    emit('clear');
}
</script>

<template>
    <div v-if="rows.length === 0 && !narrowed && $slots.empty">
        <slot name="empty" />
    </div>
    <div v-else class="overflow-hidden rounded-lg border bg-card">
        <div v-if="hasToolbar" class="flex flex-col gap-2 border-b p-3 sm:flex-row sm:flex-wrap sm:items-center">
            <div v-if="searchable" class="relative w-full sm:w-64">
                <Search
                    class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                    aria-hidden="true"
                />
                <Input
                    v-model="query"
                    type="search"
                    :placeholder="searchPlaceholder"
                    :aria-label="searchPlaceholder"
                    class="h-8 pl-8"
                />
            </div>
            <div v-if="$slots.filters" class="flex flex-wrap items-center gap-2">
                <slot name="filters" />
            </div>
            <div class="flex items-center gap-3 sm:ml-auto">
                <Button
                    v-if="narrowed && visible.length > 0"
                    variant="ghost"
                    size="sm"
                    class="h-8 text-muted-foreground"
                    @click="clear"
                >
                    Clear filters
                </Button>
                <p class="text-sm text-muted-foreground tabular-nums" aria-live="polite">{{ count }}</p>
            </div>
        </div>

        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead
                        v-for="column in columns"
                        :key="column.key"
                        :aria-sort="ariaSort(column)"
                        :class="columnClass(column)"
                    >
                        <span v-if="column.srOnly" class="sr-only">{{ column.label }}</span>
                        <button
                            v-else-if="column.sort"
                            type="button"
                            :class="[
                                '-mx-1.5 inline-flex h-7 items-center gap-1 rounded-md px-1.5 transition-colors hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none',
                                column.align === 'end' && 'flex-row-reverse',
                                sort?.key === column.key && 'text-foreground',
                            ]"
                            @click="toggleSort(column.key)"
                        >
                            {{ column.label }}
                            <ArrowUp
                                v-if="sort?.key === column.key && sort.direction === 'asc'"
                                class="size-3.5"
                                aria-hidden="true"
                            />
                            <ArrowDown v-else-if="sort?.key === column.key" class="size-3.5" aria-hidden="true" />
                            <ChevronsUpDown v-else class="size-3.5 opacity-50" aria-hidden="true" />
                        </button>
                        <template v-else>{{ column.label }}</template>
                    </TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="(row, index) in visible" :key="rowKey(row)" class="relative">
                    <TableCell v-for="column in columns" :key="column.key" :class="columnClass(column)">
                        <slot
                            v-if="slots[`cell-${column.key}`]"
                            :name="`cell-${column.key}`"
                            :row="row"
                            :index="index"
                        />
                        <template v-else>{{ display(row, column.key) }}</template>
                    </TableCell>
                </TableRow>
                <TableRow v-if="visible.length === 0">
                    <TableCell :colspan="columns.length" class="py-12 text-center whitespace-normal">
                        <div class="flex flex-col items-center gap-2">
                            <SearchX v-if="narrowed" class="size-6 text-muted-foreground" aria-hidden="true" />
                            <p class="font-medium">
                                {{ narrowed ? `No ${noun[1]} match your filters` : `No ${noun[1]} yet` }}
                            </p>
                            <Button v-if="narrowed" variant="outline" size="sm" class="mt-1" @click="clear">
                                Clear filters
                            </Button>
                        </div>
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
</template>
