<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { CreditCard, LayoutDashboard, Server, Shield, ShoppingBag, User } from '@lucide/vue';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import BalancePill from '@/components/BalancePill.vue';
import NotificationBell from '@/components/NotificationBell.vue';
import SidebarNav from '@/components/SidebarNav.vue';
import UserMenu from '@/components/UserMenu.vue';
import { Separator } from '@/components/ui/separator';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
    SidebarInset,
    SidebarProvider,
    SidebarRail,
    SidebarTrigger,
} from '@/components/ui/sidebar';
import type { NavItem } from '@/types';

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);

const items: NavItem[] = [
    { title: 'Dashboard', href: '/dashboard', icon: LayoutDashboard },
    { title: 'Servers', href: '/servers', icon: Server },
    { title: 'Store', href: '/', icon: ShoppingBag },
    { title: 'Billing', href: '/billing', icon: CreditCard },
    { title: 'Account', href: '/account', icon: User },
];

const adminItems: NavItem[] = [{ title: 'Admin', href: '/admin', icon: Shield }];
</script>

<template>
    <SidebarProvider>
        <Sidebar collapsible="icon" variant="inset">
            <SidebarHeader>
                <Link href="/dashboard" class="flex h-10 items-center px-1.5">
                    <AppLogo class="group-data-[collapsible=icon]:[&>span:last-child]:hidden" />
                </Link>
            </SidebarHeader>
            <SidebarContent>
                <SidebarNav label="Panel" :items="items" />
                <SidebarNav v-if="user?.is_admin" label="Administration" :items="adminItems" />
            </SidebarContent>
            <SidebarFooter>
                <p class="px-2 pb-1 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
                    Need more power? <Link href="/" class="font-medium text-primary hover:underline">Browse plans</Link>
                </p>
            </SidebarFooter>
            <SidebarRail />
        </Sidebar>
        <SidebarInset>
            <header
                class="sticky top-0 z-20 flex h-14 shrink-0 items-center gap-2 border-b bg-background/80 px-4 backdrop-blur"
            >
                <SidebarTrigger class="-ml-1" />
                <Separator orientation="vertical" class="mr-1 data-[orientation=vertical]:h-5" />
                <div class="min-w-0 flex-1 text-sm text-muted-foreground">
                    <slot name="header" />
                </div>
                <BalancePill class="hidden sm:inline-flex" />
                <NotificationBell />
                <UserMenu compact />
            </header>
            <main class="flex flex-1 flex-col gap-6 p-4 md:p-6 lg:p-8">
                <slot />
            </main>
        </SidebarInset>
        <AppToaster />
    </SidebarProvider>
</template>
