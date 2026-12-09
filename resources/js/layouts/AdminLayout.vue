<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import {
    ArrowLeft,
    Blocks,
    Boxes,
    Coins,
    FolderTree,
    Gamepad2,
    Gauge,
    Network,
    Package,
    Server,
    Settings,
    Users,
} from '@lucide/vue';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import NotificationBell from '@/components/NotificationBell.vue';
import SidebarNav from '@/components/SidebarNav.vue';
import UserMenu from '@/components/UserMenu.vue';
import { Badge } from '@/components/ui/badge';
import { Separator } from '@/components/ui/separator';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
    SidebarInset,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarProvider,
    SidebarRail,
    SidebarTrigger,
} from '@/components/ui/sidebar';
import type { NavItem } from '@/types';

const catalog: NavItem[] = [
    { title: 'Categories', href: '/admin/categories', icon: FolderTree },
    { title: 'Products', href: '/admin/products', icon: Package },
    { title: 'Addons', href: '/admin/addons', icon: Blocks },
    { title: 'Game templates', href: '/admin/game-templates', icon: Gamepad2 },
];

const general: NavItem[] = [
    { title: 'Overview', href: '/admin', icon: Gauge, exact: true },
    { title: 'Users', href: '/admin/users', icon: Users },
];

const infrastructure: NavItem[] = [
    { title: 'Servers', href: '/admin/servers', icon: Server },
    { title: 'Allocations', href: '/admin/allocations', icon: Network },
    { title: 'Settings', href: '/admin/settings', icon: Settings, exact: true },
    { title: 'Billing settings', href: '/admin/settings/billing', icon: Coins },
];
</script>

<template>
    <SidebarProvider>
        <Sidebar collapsible="icon" variant="inset">
            <SidebarHeader>
                <Link href="/admin" class="flex h-10 items-center gap-2 px-1.5">
                    <AppLogo class="group-data-[collapsible=icon]:[&>span:last-child]:hidden" />
                    <Badge variant="outline" class="group-data-[collapsible=icon]:hidden">Admin</Badge>
                </Link>
            </SidebarHeader>
            <SidebarContent>
                <SidebarNav :items="general" />
                <SidebarNav label="Catalog" :items="catalog" />
                <SidebarNav label="Infrastructure" :items="infrastructure" />
            </SidebarContent>
            <SidebarFooter>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton as-child tooltip="Back to dashboard">
                            <Link href="/dashboard">
                                <ArrowLeft />
                                <span>Back to dashboard</span>
                            </Link>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                    <SidebarMenuItem>
                        <SidebarMenuButton as-child tooltip="Storefront">
                            <Link href="/">
                                <Boxes />
                                <span>Storefront</span>
                            </Link>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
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
                    <slot name="header">Administration</slot>
                </div>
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
