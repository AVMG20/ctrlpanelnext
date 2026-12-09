<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { CircleAlert, CircleCheck, Info, TriangleAlert } from '@lucide/vue';
import { computed } from 'vue';

import { formatRelative } from '@/lib/dates';
import { cn } from '@/lib/utils';
import type { AppNotification, NotificationLevel } from '@/types';

const props = defineProps<{ notification: AppNotification; compact?: boolean }>();

const levels: Record<NotificationLevel, { icon: typeof Info; classes: string }> = {
    info: { icon: Info, classes: 'bg-info/10 text-info' },
    success: { icon: CircleCheck, classes: 'bg-success/10 text-success' },
    warning: { icon: TriangleAlert, classes: 'bg-warning/10 text-warning' },
    danger: { icon: CircleAlert, classes: 'bg-destructive/10 text-destructive' },
};

const level = computed(() => levels[props.notification.level] ?? levels.info);
const unread = computed(() => props.notification.read_at === null);

function open() {
    router.patch(`/notifications/${props.notification.id}`, {}, { preserveScroll: true });
}
</script>

<template>
    <button
        type="button"
        :class="
            cn(
                'flex w-full items-start gap-3 rounded-md text-left transition-colors hover:bg-accent focus-visible:bg-accent focus-visible:outline-none',
                compact ? 'px-2 py-2' : 'px-3 py-3',
            )
        "
        @click="open"
    >
        <span :class="cn('mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-full', level.classes)">
            <component :is="level.icon" class="size-3.5" />
        </span>
        <span class="min-w-0 flex-1">
            <span class="flex items-start justify-between gap-2">
                <span :class="cn('text-sm leading-5', unread ? 'font-semibold' : 'font-medium text-muted-foreground')">
                    {{ notification.title }}
                </span>
                <span class="shrink-0 text-[11px] leading-5 text-muted-foreground tabular-nums">
                    {{ formatRelative(notification.created_at) }}
                </span>
            </span>
            <span
                v-if="notification.body"
                :class="cn('mt-0.5 block text-xs text-muted-foreground', compact && 'line-clamp-2')"
            >
                {{ notification.body }}
            </span>
        </span>
        <span v-if="unread" class="mt-2 size-2 shrink-0 rounded-full bg-primary" aria-label="Unread" />
    </button>
</template>
