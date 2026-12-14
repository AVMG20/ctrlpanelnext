<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowRight } from '@lucide/vue';
import { computed } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import { Badge } from '@/components/ui/badge';
import { formatCpu, formatMemory } from '@/lib/credits';
import { cn } from '@/lib/utils';
import type { ProductCard } from '@/types';

/** `showGame` names the product's game, for lists that mix games. */
const props = defineProps<{ product: ProductCard; showGame?: boolean }>();

const href = computed(() => `/store/${props.product.category_slug}/${props.product.slug}`);

const specs = computed(() => [
    { label: 'Memory', value: formatMemory(props.product.memory_mb) },
    { label: 'CPU', value: formatCpu(props.product.cpu_percent) },
    { label: 'Storage', value: formatMemory(props.product.disk_mb) },
    { label: 'Ports', value: String(props.product.ports) },
    { label: 'Backups', value: String(props.product.backups) },
]);
</script>

<template>
    <article
        :class="
            cn(
                'group relative flex flex-col rounded-lg border-2 bg-card p-8 transition-colors duration-(--dur-micro) ease-out focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-ring',
                product.in_stock ? 'hover:border-foreground' : 'opacity-75',
            )
        "
    >
        <div class="flex items-start justify-between gap-3">
            <h3 class="text-title leading-tight font-black">
                <Link :href="href" class="outline-none after:absolute after:inset-0 after:rounded-lg">
                    {{ product.name }}
                </Link>
            </h3>
            <Badge v-if="!product.in_stock" variant="outline" class="rounded-none border-2 font-bold">Sold out</Badge>
            <Badge v-else-if="product.badge" class="rounded-none font-bold">{{ product.badge }}</Badge>
        </div>
        <p v-if="showGame" class="mt-2 flex items-center gap-2 text-sm font-bold">
            <CategoryIcon :icon="product.category_icon" class="size-5 rounded-sm" />
            {{ product.category_name }}
        </p>
        <p v-if="product.short_description" class="mt-2 text-muted-foreground">
            {{ product.short_description }}
        </p>

        <dl class="mt-6 mb-8 grid grid-cols-3 gap-x-2 gap-y-4 border-t pt-4 sm:grid-cols-5">
            <div v-for="spec in specs" :key="spec.label" class="flex min-w-0 flex-col-reverse">
                <dt class="truncate text-xs text-muted-foreground">{{ spec.label }}</dt>
                <dd class="truncate text-sm font-black tabular-nums">{{ spec.value }}</dd>
            </div>
        </dl>

        <div class="mt-auto flex flex-wrap items-end justify-between gap-4">
            <div>
                <p class="flex items-baseline gap-2">
                    <span class="figure text-figure">{{ product.price_per_month_formatted }}</span>
                    <span class="text-sm font-bold">credits / mo</span>
                </p>
                <p class="mt-2 text-sm text-muted-foreground">
                    <span class="tabular-nums">{{ product.price_per_hour_formatted }}</span> credits an hour, cancel
                    anytime
                </p>
            </div>
            <span
                :class="
                    cn(
                        'inline-flex h-11 shrink-0 items-center gap-2 rounded-lg border-2 px-4 text-sm font-bold',
                        product.in_stock
                            ? 'border-foreground bg-primary text-primary-foreground'
                            : 'border-border text-muted-foreground',
                    )
                "
                aria-hidden="true"
            >
                {{ product.in_stock ? 'Configure' : 'Out of stock' }}
                <ArrowRight v-if="product.in_stock" class="size-4" />
            </span>
        </div>
    </article>
</template>
