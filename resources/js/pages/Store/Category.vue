<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { PackageOpen } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import ProductCard from '@/components/ProductCard.vue';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import type { ProductCard as ProductCardData } from '@/types';

defineOptions({ layout: StoreLayout });

defineProps<{
    category: {
        name: string;
        slug: string;
        description: string | null;
        content_before: string | null;
        content_after: string | null;
    };
    products: ProductCardData[];
}>();
</script>

<template>
    <section class="relative border-b">
        <div class="bg-hero-gradient pointer-events-none absolute inset-0 opacity-70" />
        <div class="relative mx-auto max-w-7xl px-4 py-14 sm:px-6">
            <nav class="text-sm text-muted-foreground">
                <Link href="/" class="hover:text-foreground">Store</Link>
                <span class="mx-2">/</span>
                <span class="text-foreground">{{ category.name }}</span>
            </nav>
            <h1 class="mt-3 text-3xl font-bold tracking-tight sm:text-4xl">{{ category.name }}</h1>
            <p v-if="category.description" class="mt-3 max-w-2xl text-muted-foreground">{{ category.description }}</p>
        </div>
    </section>

    <section class="mx-auto flex max-w-7xl flex-col gap-10 px-4 py-12 sm:px-6">
        <!-- Admin-authored HTML from the category settings... -->
        <div v-if="category.content_before" class="store-content" v-html="category.content_before" />

        <div v-if="products.length > 0" class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <ProductCard v-for="product in products" :key="product.id" :product="product" />
        </div>
        <EmptyState
            v-else
            :icon="PackageOpen"
            :title="`No ${category.name} plans yet`"
            description="Plans for this game will appear here as soon as they are published."
        >
            <Button variant="outline" as-child><Link href="/">Browse other games</Link></Button>
        </EmptyState>

        <div v-if="category.content_after" class="store-content" v-html="category.content_after" />
    </section>
</template>
