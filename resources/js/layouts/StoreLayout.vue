<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import BalancePill from '@/components/BalancePill.vue';
import RichContent from '@/components/RichContent.vue';
import ThemeToggle from '@/components/ThemeToggle.vue';
import UserMenu from '@/components/UserMenu.vue';
import { Button } from '@/components/ui/button';
import { isActive } from '@/lib/navigation';
import type { StoreContent } from '@/types';

interface NavCategory {
    name: string;
    slug: string;
}

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);
const storeName = computed(() => page.props.branding?.store_name ?? page.props.name);
const categories = computed<NavCategory[]>(() =>
    Array.isArray(page.props.categories) ? (page.props.categories as NavCategory[]) : [],
);
const storeContent = computed(() => (page.props.store_content as StoreContent | undefined) ?? null);
const year = new Date().getFullYear();

function linkClass(href: string, exact = false) {
    return isActive(page.url, href, exact) ? 'text-foreground' : 'text-muted-foreground hover:text-foreground';
}
</script>

<template>
    <div class="flex min-h-svh flex-col">
        <header class="sticky top-0 z-30 border-b bg-background/75 backdrop-blur-lg">
            <div class="mx-auto flex h-16 w-full max-w-7xl items-center gap-6 px-4 sm:px-6">
                <Link href="/" class="shrink-0"><AppLogo /></Link>
                <nav class="hidden items-center gap-5 text-sm font-medium md:flex">
                    <Link href="/" :class="['transition-colors', linkClass('/', true)]">Store</Link>
                    <Link
                        v-for="category in categories"
                        :key="category.slug"
                        :href="`/store/${category.slug}`"
                        :class="['transition-colors', linkClass(`/store/${category.slug}`)]"
                    >
                        {{ category.name }}
                    </Link>
                </nav>
                <div class="ml-auto flex items-center gap-2">
                    <ThemeToggle />
                    <template v-if="user">
                        <BalancePill class="hidden sm:inline-flex" />
                        <Button variant="outline" size="sm" as-child class="hidden sm:inline-flex">
                            <Link href="/dashboard">Dashboard</Link>
                        </Button>
                        <UserMenu compact />
                    </template>
                    <template v-else>
                        <Button variant="ghost" size="sm" as-child><Link href="/login">Log in</Link></Button>
                        <Button size="sm" as-child><Link href="/register">Get started</Link></Button>
                    </template>
                </div>
            </div>
        </header>

        <div v-if="storeContent?.header_html" class="border-b bg-primary/5">
            <RichContent
                :html="storeContent.header_html"
                class="mx-auto w-full max-w-7xl px-4 py-3 text-foreground sm:px-6 [&>:first-child]:mt-0 [&>:last-child]:mb-0"
            />
        </div>

        <main class="flex-1">
            <slot />
        </main>

        <div v-if="storeContent?.footer_html" class="border-t bg-card/40">
            <RichContent :html="storeContent.footer_html" class="mx-auto w-full max-w-7xl px-4 py-8 sm:px-6" />
        </div>

        <footer class="border-t">
            <div
                class="mx-auto flex w-full max-w-7xl flex-col gap-4 px-4 py-8 text-sm text-muted-foreground sm:flex-row sm:items-center sm:justify-between sm:px-6"
            >
                <div class="flex items-center gap-3">
                    <AppLogo :show-name="false" class="opacity-80" />
                    <span>&copy; {{ year }} {{ storeName }}</span>
                </div>
                <nav class="flex flex-wrap gap-x-5 gap-y-2">
                    <Link href="/" class="hover:text-foreground">Store</Link>
                    <Link href="/dashboard" class="hover:text-foreground">Dashboard</Link>
                    <Link href="/billing" class="hover:text-foreground">Billing</Link>
                </nav>
            </div>
        </footer>
        <AppToaster />
    </div>
</template>
