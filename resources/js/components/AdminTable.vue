<script setup lang="ts">
import type { Component } from 'vue';

import EmptyState from '@/components/EmptyState.vue';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import type { AdminColumn as Column } from '@/types';

defineProps<{
    rows: Record<string, unknown>[];
    columns: Column[];
    emptyIcon: Component;
    emptyTitle: string;
    emptyDescription: string;
}>();

function display(column: Column, row: Record<string, unknown>): string {
    const value = row[column.key];

    if (column.format) {
        return column.format(value, row);
    }

    if (value === null || value === undefined || value === '') {
        return '—';
    }

    if (typeof value === 'boolean') {
        return value ? 'Yes' : 'No';
    }

    return typeof value === 'object' ? JSON.stringify(value) : String(value);
}
</script>

<template>
    <div v-if="rows.length > 0" class="overflow-hidden rounded-lg border bg-card">
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead v-for="column in columns" :key="column.key">{{ column.label }}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="(row, index) in rows" :key="String(row.id ?? row.uuid ?? index)">
                    <TableCell v-for="column in columns" :key="column.key" class="tabular-nums">
                        {{ display(column, row) }}
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
    <EmptyState v-else :icon="emptyIcon" :title="emptyTitle" :description="emptyDescription" />
</template>
