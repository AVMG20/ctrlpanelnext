<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowRight, Cpu, HardDrive, MemoryStick } from '@lucide/vue';

import { Badge } from '@/components/ui/badge';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { ProductCard } from '@/types';

defineProps<{ product: ProductCard }>();
</script>

<template>
    <Link
        :href="`/store/${product.category_slug}/${product.slug}`"
        class="group relative flex flex-col rounded-xl border bg-card p-5 transition-all hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-lg hover:shadow-primary/5"
    >
        <div class="flex items-start justify-between gap-3">
            <h3 class="text-lg font-semibold">{{ product.name }}</h3>
            <Badge v-if="product.badge">{{ product.badge }}</Badge>
        </div>
        <p v-if="product.short_description" class="mt-1.5 text-sm text-muted-foreground">
            {{ product.short_description }}
        </p>
        <ul class="mt-5 grid gap-2 text-sm">
            <li class="flex items-center gap-2">
                <MemoryStick class="size-4 text-primary" /> {{ formatMemory(product.memory_mb) }} RAM
            </li>
            <li class="flex items-center gap-2">
                <Cpu class="size-4 text-primary" /> {{ formatCpu(product.cpu_percent) }}
            </li>
            <li class="flex items-center gap-2">
                <HardDrive class="size-4 text-primary" /> {{ formatMemory(product.disk_mb) }} storage
            </li>
        </ul>
        <div class="mt-6 flex items-end justify-between border-t pt-4">
            <div>
                <span class="font-heading text-2xl font-semibold tabular-nums">{{
                    product.price_per_month_formatted
                }}</span>
                <span class="ml-1 text-sm text-muted-foreground">credits / month</span>
            </div>
            <ArrowRight
                class="size-5 text-muted-foreground transition-transform group-hover:translate-x-0.5 group-hover:text-primary"
            />
        </div>
    </Link>
</template>
