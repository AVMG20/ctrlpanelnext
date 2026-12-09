<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { EyeOff, PackageOpen } from '@lucide/vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import EmptyState from '@/components/EmptyState.vue';
import ProductCard from '@/components/ProductCard.vue';
import RichContent from '@/components/RichContent.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { cn } from '@/lib/utils';
import type { ProductCard as ProductCardData } from '@/types';

defineOptions({ layout: StoreLayout });

defineProps<{
    category: {
        name: string;
        slug: string;
        description: string | null;
        icon: string | null;
        image_url: string | null;
        is_visible: boolean;
        content_before: string | null;
        content_after: string | null;
    };
    products: ProductCardData[];
}>();
</script>

<template>
    <section class="relative overflow-hidden border-b">
        <template v-if="category.image_url">
            <img :src="category.image_url" alt="" class="absolute inset-0 size-full object-cover" />
            <div class="absolute inset-0 bg-linear-to-r from-black/90 via-black/65 to-black/25" />
        </template>
        <div v-else class="bg-hero-gradient pointer-events-none absolute inset-0 opacity-70" />
        <div
            :class="
                cn(
                    'relative mx-auto max-w-7xl px-4 py-12 sm:px-6 sm:py-14',
                    category.image_url && 'text-white sm:py-20',
                )
            "
        >
            <nav
                aria-label="Breadcrumb"
                :class="cn('text-sm', category.image_url ? 'text-white/70' : 'text-muted-foreground')"
            >
                <Link href="/" :class="category.image_url ? 'hover:text-white' : 'hover:text-foreground'">Store</Link>
                <span class="mx-2" aria-hidden="true">/</span>
                <span :class="category.image_url ? 'text-white' : 'text-foreground'" aria-current="page">{{
                    category.name
                }}</span>
            </nav>
            <div class="mt-5 flex items-center gap-4">
                <CategoryIcon :icon="category.icon" class="size-14 shrink-0 shadow-lg sm:size-16" />
                <div class="min-w-0">
                    <h1 class="text-3xl font-bold tracking-tight sm:text-4xl">{{ category.name }}</h1>
                    <p
                        v-if="category.description"
                        :class="cn('mt-2 max-w-2xl', category.image_url ? 'text-white/80' : 'text-muted-foreground')"
                    >
                        {{ category.description }}
                    </p>
                </div>
            </div>
        </div>
    </section>

    <section class="mx-auto flex max-w-7xl flex-col gap-10 px-4 py-12 sm:px-6">
        <Alert v-if="!category.is_visible" class="border-warning/30 bg-warning/10">
            <EyeOff class="text-warning" />
            <AlertDescription>This category is hidden. Only admins can see this preview.</AlertDescription>
        </Alert>

        <RichContent :html="category.content_before" class="max-w-3xl" />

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

        <RichContent :html="category.content_after" class="max-w-3xl" />
    </section>
</template>
