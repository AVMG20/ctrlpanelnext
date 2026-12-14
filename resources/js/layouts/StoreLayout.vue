<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { ArrowLeft, Eye } from '@lucide/vue';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import BalancePill from '@/components/BalancePill.vue';
import RichContent from '@/components/RichContent.vue';
import ThemeToggle from '@/components/ThemeToggle.vue';
import UserMenu from '@/components/UserMenu.vue';
import { Button } from '@/components/ui/button';
import { isActive } from '@/lib/navigation';
import type { DraftPreview, StoreContent } from '@/types';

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
const draftPreview = computed(() => (page.props.draft_preview as DraftPreview | null | undefined) ?? null);
const year = new Date().getFullYear();

function linkClass(href: string, exact = false) {
    return isActive(page.url, href, exact)
        ? 'text-foreground underline decoration-answer decoration-2 underline-offset-8'
        : 'text-muted-foreground hover:text-foreground';
}
</script>

<template>
    <div class="flex min-h-svh flex-col">
        <div v-if="draftPreview" role="status" class="border-b-2 border-warning bg-warning/10">
            <div class="shell flex flex-wrap items-center justify-between gap-x-6 gap-y-1 py-2 text-sm">
                <p class="flex items-center gap-2">
                    <Eye class="size-4 shrink-0 text-warning" aria-hidden="true" />
                    <span><span class="font-bold">Draft preview.</span> Customers still see the published page.</span>
                </p>
                <a
                    :href="draftPreview.edit_url"
                    class="inline-flex items-center gap-1 font-bold underline decoration-warning decoration-2 underline-offset-4"
                >
                    <ArrowLeft class="size-4" aria-hidden="true" /> Back to the editor
                </a>
            </div>
        </div>
        <div v-if="storeContent?.header_html" class="bg-primary text-primary-foreground">
            <RichContent
                :html="storeContent.header_html"
                class="shell py-2.5 text-sm font-bold text-primary-foreground [&_a]:text-primary-foreground [&_a]:decoration-primary-foreground [&>:first-child]:mt-0 [&>:last-child]:mb-0"
            />
        </div>

        <header class="sticky top-0 z-30 border-b-2 bg-card">
            <div class="shell flex flex-wrap items-center gap-x-8">
                <Link href="/" class="flex h-16 shrink-0 items-center" :aria-label="`${storeName} store`">
                    <AppLogo />
                </Link>
                <nav
                    aria-label="Games"
                    class="order-last -mx-(--gutter) flex w-[calc(100%+2*var(--gutter))] gap-6 overflow-x-auto border-t px-(--gutter) py-3 text-sm font-bold whitespace-nowrap lg:order-none lg:mx-0 lg:w-auto lg:flex-1 lg:border-0 lg:px-0"
                >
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
                <div class="ml-auto flex h-16 items-center gap-2 lg:ml-0">
                    <ThemeToggle />
                    <template v-if="user">
                        <BalancePill class="hidden sm:inline-flex" />
                        <Button variant="press-quiet" size="sm" as-child class="hidden sm:inline-flex">
                            <Link href="/dashboard">Dashboard</Link>
                        </Button>
                        <UserMenu compact />
                    </template>
                    <template v-else>
                        <Button variant="ghost" size="sm" as-child class="font-bold"
                            ><Link href="/login">Log in</Link></Button
                        >
                        <Button variant="press" size="sm" as-child><Link href="/register">Create account</Link></Button>
                    </template>
                </div>
            </div>
        </header>

        <main class="flex-1">
            <slot />
        </main>

        <footer class="mt-30 border-t-2 bg-card">
            <RichContent
                v-if="storeContent?.footer_html"
                :html="storeContent.footer_html"
                class="shell border-b py-12"
            />
            <div class="shell grid gap-8 py-12 md:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] md:items-end">
                <AppLogo />
                <p class="max-w-[65ch] text-sm text-muted-foreground md:justify-self-end md:text-right">
                    &copy; {{ year }} {{ storeName }}. Browse the
                    <Link
                        href="/"
                        class="font-bold text-foreground underline decoration-answer decoration-2 underline-offset-4"
                        >store</Link
                    >, run your servers from the
                    <Link
                        href="/dashboard"
                        class="font-bold text-foreground underline decoration-answer decoration-2 underline-offset-4"
                        >dashboard</Link
                    >
                    and top up credits under
                    <Link
                        href="/billing"
                        class="font-bold text-foreground underline decoration-answer decoration-2 underline-offset-4"
                        >billing</Link
                    >.
                </p>
            </div>
        </footer>
        <AppToaster />
    </div>
</template>
