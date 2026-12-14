<script setup lang="ts">
import type { StatusView, Tone } from '@/lib/server-live';

defineProps<{ status: StatusView }>();

const tones: Record<Tone, { classes: string; dot: string }> = {
    success: { classes: 'border-success/30 bg-success/10 text-success', dot: 'bg-success' },
    info: { classes: 'border-info/30 bg-info/10 text-info', dot: 'bg-info' },
    warning: { classes: 'border-warning/30 bg-warning/10 text-warning', dot: 'bg-warning' },
    destructive: { classes: 'border-destructive/30 bg-destructive/10 text-destructive', dot: 'bg-destructive' },
    muted: { classes: 'border-border bg-muted text-muted-foreground', dot: 'bg-muted-foreground' },
};
</script>

<template>
    <span
        :class="[
            'inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs font-medium whitespace-nowrap tabular-nums',
            tones[status.tone].classes,
        ]"
        role="status"
        :title="status.detail ?? undefined"
    >
        <span :class="['size-1.5 rounded-full', tones[status.tone].dot, status.pulsing && 'animate-pulse']" />
        {{ status.label }}
    </span>
</template>
