<script setup lang="ts">
import { Link, router, usePage } from '@inertiajs/vue3';
import { ChevronsUpDown, CreditCard, LayoutDashboard, LogOut, Moon, Shield, Sun, User } from '@lucide/vue';
import { computed } from 'vue';

import { Avatar, AvatarFallback } from '@/components/ui/avatar';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useAppearance } from '@/lib/appearance';

withDefaults(defineProps<{ compact?: boolean }>(), { compact: false });

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);
const initials = computed(() =>
    (user.value?.name ?? '?')
        .split(/\s+/)
        .map((part) => part[0])
        .join('')
        .slice(0, 2)
        .toUpperCase(),
);

const { appearance, toggleAppearance } = useAppearance();

function logout() {
    router.post('/logout');
}
</script>

<template>
    <DropdownMenu v-if="user">
        <DropdownMenuTrigger
            class="flex items-center gap-2 rounded-md p-1 text-left text-sm outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
        >
            <Avatar class="size-8 rounded-md">
                <AvatarFallback class="rounded-md bg-primary/15 text-xs font-semibold text-primary">
                    {{ initials }}
                </AvatarFallback>
            </Avatar>
            <template v-if="!compact">
                <span class="hidden min-w-0 flex-col leading-tight sm:flex">
                    <span class="truncate font-medium">{{ user.name }}</span>
                    <span class="truncate text-xs text-muted-foreground">{{ user.email }}</span>
                </span>
                <ChevronsUpDown class="hidden size-4 text-muted-foreground sm:block" />
            </template>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-60">
            <DropdownMenuLabel class="font-normal">
                <div class="flex flex-col">
                    <span class="truncate text-sm font-medium">{{ user.name }}</span>
                    <span class="truncate text-xs text-muted-foreground">{{ user.email }}</span>
                </div>
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
                <DropdownMenuItem as-child>
                    <Link href="/dashboard"><LayoutDashboard /> Dashboard</Link>
                </DropdownMenuItem>
                <DropdownMenuItem as-child>
                    <Link href="/billing"><CreditCard /> Billing</Link>
                </DropdownMenuItem>
                <DropdownMenuItem as-child>
                    <Link href="/account"><User /> Account</Link>
                </DropdownMenuItem>
                <DropdownMenuItem v-if="user.is_admin" as-child>
                    <Link href="/admin"><Shield /> Admin</Link>
                </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem @select.prevent="toggleAppearance">
                <Sun v-if="appearance === 'dark'" />
                <Moon v-else />
                {{ appearance === 'dark' ? 'Light mode' : 'Dark mode' }}
            </DropdownMenuItem>
            <DropdownMenuItem variant="destructive" @select="logout"><LogOut /> Log out</DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
