<script setup lang="ts">
import { Link, router, usePage } from '@inertiajs/vue3';
import { Bell, BellOff, CheckCheck } from '@lucide/vue';
import { computed } from 'vue';

import NotificationItem from '@/components/NotificationItem.vue';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

const page = usePage();
const unread = computed(() => page.props.notifications?.unread_count ?? 0);
const recent = computed(() => page.props.notifications?.recent ?? []);

function markAllRead() {
    router.post('/notifications/reads', {}, { preserveScroll: true });
}
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button variant="ghost" size="icon-sm" class="relative" aria-label="Notifications">
                <Bell />
                <span
                    v-if="unread > 0"
                    class="absolute -top-0.5 -right-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-primary px-1 text-[10px] font-semibold text-primary-foreground tabular-nums"
                >
                    {{ unread > 99 ? '99+' : unread }}
                </span>
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-88 max-w-[calc(100vw-2rem)]">
            <DropdownMenuLabel class="flex items-center justify-between gap-2">
                <span>Notifications</span>
                <Button
                    v-if="unread > 0"
                    variant="ghost"
                    size="sm"
                    class="h-7 px-2 text-xs font-normal text-muted-foreground"
                    @click="markAllRead"
                >
                    <CheckCheck class="size-3.5" />
                    Mark all read
                </Button>
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            <div v-if="recent.length > 0" class="flex flex-col gap-0.5 p-1">
                <NotificationItem
                    v-for="notification in recent"
                    :key="notification.id"
                    :notification="notification"
                    compact
                />
            </div>
            <div v-else class="flex flex-col items-center gap-2 px-4 py-8 text-center">
                <BellOff class="size-6 text-muted-foreground" />
                <p class="text-sm font-medium">No notifications yet</p>
                <p class="text-xs text-muted-foreground">Server and billing updates will show up here.</p>
            </div>
            <DropdownMenuSeparator />
            <DropdownMenuItem as-child class="justify-center">
                <Link href="/notifications">View all</Link>
            </DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
