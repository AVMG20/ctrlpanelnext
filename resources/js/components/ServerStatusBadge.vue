<script setup lang="ts">
import { computed } from 'vue';

import type { ServerStatus } from '@/types';

const props = defineProps<{ status: ServerStatus }>();

const styles: Record<ServerStatus, { label: string; classes: string; dot: string }> = {
    installing: { label: 'Installing', classes: 'border-info/30 bg-info/10 text-info', dot: 'bg-info animate-pulse' },
    install_failed: {
        label: 'Install failed',
        classes: 'border-destructive/30 bg-destructive/10 text-destructive',
        dot: 'bg-destructive',
    },
    active: { label: 'Active', classes: 'border-success/30 bg-success/10 text-success', dot: 'bg-success' },
    suspended: { label: 'Suspended', classes: 'border-warning/30 bg-warning/10 text-warning', dot: 'bg-warning' },
    cancelled: {
        label: 'Cancelled',
        classes: 'border-border bg-muted text-muted-foreground',
        dot: 'bg-muted-foreground',
    },
    deleting: {
        label: 'Deleting',
        classes: 'border-destructive/30 bg-destructive/10 text-destructive',
        dot: 'bg-destructive animate-pulse',
    },
    terminated: {
        label: 'Terminated',
        classes: 'border-destructive/30 bg-destructive/10 text-destructive',
        dot: 'bg-destructive',
    },
};

const style = computed(() => styles[props.status] ?? styles.cancelled);
</script>

<template>
    <span
        :class="[
            'inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-medium whitespace-nowrap',
            style.classes,
        ]"
    >
        <span :class="['size-1.5 rounded-full', style.dot]" />
        {{ style.label }}
    </span>
</template>
