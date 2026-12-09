<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { Bell, BellOff } from '@lucide/vue';
import { computed } from 'vue';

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
        <DropdownMenuContent align="end" class="w-80">
            <DropdownMenuLabel class="flex items-center justify-between">
                <span>Notifications</span>
                <span v-if="unread > 0" class="text-xs font-normal text-muted-foreground">{{ unread }} unread</span>
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            <div class="flex flex-col items-center gap-2 px-4 py-8 text-center">
                <BellOff class="size-6 text-muted-foreground" />
                <p class="text-sm font-medium">No notifications yet</p>
                <p class="text-xs text-muted-foreground">Server and billing updates will show up here.</p>
            </div>
            <DropdownMenuSeparator />
            <DropdownMenuItem disabled class="justify-center">View all</DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
