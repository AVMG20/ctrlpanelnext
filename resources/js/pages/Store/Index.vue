<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { ArrowRight, Clock, Gamepad2, LayoutGrid, Sparkles, Zap } from '@lucide/vue';
import { computed } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import EmptyState from '@/components/EmptyState.vue';
import ProductCard from '@/components/ProductCard.vue';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import type { CategorySummary, ProductCard as ProductCardData } from '@/types';

defineOptions({ layout: StoreLayout });

const props = defineProps<{ categories: CategorySummary[]; featured: ProductCardData[] }>();

const page = usePage();
const storeName = computed(() => page.props.branding?.store_name ?? page.props.name);
const user = computed(() => page.props.auth?.user ?? null);
const firstCategory = computed(() => props.categories[0] ?? null);

const highlights = [
    { icon: Zap, title: 'Online in minutes', text: 'Your server installs itself right after checkout.' },
    { icon: Clock, title: 'Billed by the hour', text: 'Credits are charged hourly, so you only pay while it exists.' },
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
                    <Sparkles class="size-3.5" /> {{ storeName }} game servers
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
                        <a href="#games">Browse games <ArrowRight /></a>
                    </Button>
                    <Button v-if="user" size="lg" variant="outline" as-child>
                        <Link href="/dashboard">Open dashboard</Link>
                    </Button>
                    <Button v-else-if="firstCategory" size="lg" variant="outline" as-child>
                        <Link :href="`/store/${firstCategory.slug}`">See {{ firstCategory.name }} plans</Link>
                    </Button>
                </div>
            </div>
            <ul class="mt-14 grid max-w-4xl gap-4 sm:grid-cols-3">
                <li v-for="item in highlights" :key="item.title" class="flex gap-3">
                    <span
                        class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary"
                    >
                        <component :is="item.icon" class="size-4.5" />
                    </span>
                    <span>
                        <span class="block text-sm font-medium">{{ item.title }}</span>
                        <span class="mt-0.5 block text-sm text-muted-foreground">{{ item.text }}</span>
                    </span>
                </li>
            </ul>
        </div>
    </section>

    <section v-if="featured.length > 0" class="mx-auto max-w-7xl px-4 pt-16 sm:px-6">
        <div class="flex items-end justify-between gap-4">
            <div>
                <h2 class="text-2xl font-semibold tracking-tight">Featured plans</h2>
                <p class="mt-1 text-sm text-muted-foreground">Our most popular servers, ready to deploy.</p>
            </div>
        </div>
        <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <ProductCard v-for="product in featured" :key="product.id" :product="product" />
        </div>
    </section>

    <section id="games" class="mx-auto max-w-7xl scroll-mt-20 px-4 py-16 sm:px-6">
        <template v-if="categories.length > 0">
            <h2 class="text-2xl font-semibold tracking-tight">Games</h2>
            <p class="mt-1 text-sm text-muted-foreground">Choose a game to see its plans.</p>
            <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <Link
                    v-for="category in categories"
                    :key="category.id"
                    :href="`/store/${category.slug}`"
                    class="group relative flex flex-col gap-4 overflow-hidden rounded-xl border bg-card p-5 transition-all hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-lg hover:shadow-primary/5"
                >
                    <div class="flex items-center gap-4">
                        <CategoryIcon :icon="category.icon" :image-url="category.image_url" class="size-14" />
                        <div class="min-w-0 flex-1">
                            <p class="text-lg font-semibold">{{ category.name }}</p>
                            <p class="text-sm text-muted-foreground">
                                {{ category.products_count }} {{ category.products_count === 1 ? 'plan' : 'plans' }}
                            </p>
                        </div>
                        <ArrowRight
                            class="size-5 text-muted-foreground transition-transform group-hover:translate-x-0.5 group-hover:text-primary"
                        />
                    </div>
                    <p v-if="category.description" class="line-clamp-2 text-sm text-muted-foreground">
                        {{ category.description }}
                    </p>
                    <p v-if="category.price_from_formatted" class="mt-auto border-t pt-3 text-sm text-muted-foreground">
                        From
                        <span class="font-heading text-base font-semibold text-foreground tabular-nums">{{
                            category.price_from_formatted
                        }}</span>
                        credits / month
                    </p>
                </Link>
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
