<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowRight, Gamepad2, LayoutGrid, ShieldCheck, Zap } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import ProductCard from '@/components/ProductCard.vue';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import type { CategorySummary, ProductCard as ProductCardData } from '@/types';

defineOptions({ layout: StoreLayout });

defineProps<{ categories: CategorySummary[]; featured: ProductCardData[] }>();

const highlights = [
    { icon: Zap, title: 'Instant deployment', text: 'Your server is installed and online within minutes of checkout.' },
    {
        icon: ShieldCheck,
        title: 'Pay as you play',
        text: 'Credits are billed hourly, so you only pay for the time you use.',
    },
    { icon: Gamepad2, title: 'Full control', text: 'Console, files, backups and startup settings in one panel.' },
];
</script>

<template>
    <section class="relative overflow-hidden border-b">
        <div class="bg-hero-gradient pointer-events-none absolute inset-0" />
        <div class="bg-grid pointer-events-none absolute inset-0" />
        <div class="relative mx-auto max-w-7xl px-4 py-20 sm:px-6 lg:py-28">
            <div class="max-w-2xl">
                <span
                    class="inline-flex items-center gap-2 rounded-full border border-primary/30 bg-primary/10 px-3 py-1 text-xs font-medium text-primary"
                >
                    <span class="size-1.5 rounded-full bg-primary" /> Game servers, ready when you are
                </span>
                <h1 class="text-gradient-primary mt-5 text-4xl font-bold tracking-tight sm:text-5xl lg:text-6xl">
                    Launch your next world in minutes.
                </h1>
                <p class="mt-5 text-lg text-muted-foreground">
                    High-performance game servers with hourly credit billing. Pick a plan, choose your software, and
                    start playing.
                </p>
                <div class="mt-8 flex flex-wrap gap-3">
                    <Button size="lg" as-child class="glow-primary">
                        <a href="#plans">Browse plans <ArrowRight /></a>
                    </Button>
                    <Button size="lg" variant="outline" as-child><Link href="/dashboard">Open dashboard</Link></Button>
                </div>
            </div>
        </div>
    </section>

    <section class="mx-auto max-w-7xl px-4 py-12 sm:px-6">
        <div class="grid gap-4 sm:grid-cols-3">
            <div v-for="item in highlights" :key="item.title" class="flex gap-3 rounded-lg border bg-card/60 p-4">
                <component :is="item.icon" class="mt-0.5 size-5 shrink-0 text-primary" />
                <div>
                    <p class="font-medium">{{ item.title }}</p>
                    <p class="mt-1 text-sm text-muted-foreground">{{ item.text }}</p>
                </div>
            </div>
        </div>
    </section>

    <section id="plans" class="mx-auto max-w-7xl scroll-mt-20 px-4 pb-20 sm:px-6">
        <template v-if="categories.length > 0">
            <h2 class="text-2xl font-semibold tracking-tight">Games</h2>
            <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <Link
                    v-for="category in categories"
                    :key="category.id"
                    :href="`/store/${category.slug}`"
                    class="group flex items-center gap-4 rounded-xl border bg-card p-5 transition-colors hover:border-primary/40"
                >
                    <img v-if="category.icon" :src="category.icon" alt="" class="size-12 rounded-lg object-cover" />
                    <span v-else class="flex size-12 items-center justify-center rounded-lg bg-primary/10 text-primary">
                        <Gamepad2 class="size-6" />
                    </span>
                    <div class="min-w-0 flex-1">
                        <p class="font-semibold">{{ category.name }}</p>
                        <p class="truncate text-sm text-muted-foreground">
                            {{ category.description ?? `${category.products_count ?? 0} plans available` }}
                        </p>
                    </div>
                    <ArrowRight class="size-4 text-muted-foreground transition-transform group-hover:translate-x-0.5" />
                </Link>
            </div>
        </template>

        <template v-if="featured.length > 0">
            <h2 class="mt-14 text-2xl font-semibold tracking-tight">Featured plans</h2>
            <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <ProductCard v-for="product in featured" :key="product.id" :product="product" />
            </div>
        </template>

        <EmptyState
            v-if="categories.length === 0 && featured.length === 0"
            :icon="LayoutGrid"
            title="The store is being stocked"
            description="No plans are available yet. Check back soon, or ask the store owner when new games are coming."
        />
    </section>
</template>
