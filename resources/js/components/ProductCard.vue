<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Archive, ArrowRight, Cpu, HardDrive, MemoryStick, Network } from '@lucide/vue';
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
    { icon: MemoryStick, label: 'RAM', value: formatMemory(props.product.memory_mb) },
    { icon: Cpu, label: 'CPU', value: formatCpu(props.product.cpu_percent) },
    { icon: HardDrive, label: 'Storage', value: formatMemory(props.product.disk_mb) },
    { icon: Network, label: 'Ports', value: String(props.product.ports) },
    { icon: Archive, label: 'Backups', value: String(props.product.backups) },
]);
</script>

<template>
    <article
        :class="
            cn(
                'group relative flex flex-col rounded-xl border bg-card p-5 transition-all focus-within:ring-3 focus-within:ring-ring/50',
                product.in_stock
                    ? 'hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-lg hover:shadow-primary/5'
                    : 'opacity-75',
            )
        "
    >
        <p v-if="showGame" class="mb-3 flex items-center gap-2 text-xs font-medium text-muted-foreground">
            <CategoryIcon :icon="product.category_icon" class="size-6 rounded-md" />
            {{ product.category_name }}
        </p>
        <div class="flex items-start justify-between gap-3">
            <h3 class="text-lg font-semibold">
                <Link :href="href" class="outline-none after:absolute after:inset-0 after:rounded-xl">
                    {{ product.name }}
                </Link>
            </h3>
            <Badge v-if="!product.in_stock" variant="outline">Sold out</Badge>
            <Badge v-else-if="product.badge">{{ product.badge }}</Badge>
        </div>
        <p v-if="product.short_description" class="mt-1.5 text-sm text-muted-foreground">
            {{ product.short_description }}
        </p>

        <dl class="mt-5 mb-6 grid grid-cols-2 gap-x-4 gap-y-2.5 text-sm">
            <div v-for="spec in specs" :key="spec.label" class="flex items-center gap-2">
                <component :is="spec.icon" class="size-4 shrink-0 text-primary" aria-hidden="true" />
                <dt class="sr-only">{{ spec.label }}</dt>
                <dd class="truncate">
                    <span class="font-medium tabular-nums">{{ spec.value }}</span>
                    <span class="ml-1 text-muted-foreground">{{ spec.label === 'CPU' ? '' : spec.label }}</span>
                </dd>
            </div>
        </dl>

        <div class="mt-auto flex items-end justify-between gap-3 border-t pt-4">
            <div>
                <p>
                    <span class="font-heading text-2xl font-semibold tabular-nums">{{
                        product.price_per_month_formatted
                    }}</span>
                    <span class="ml-1 text-sm text-muted-foreground">credits / mo</span>
                </p>
                <p class="mt-0.5 text-xs text-muted-foreground">
                    <span class="tabular-nums">{{ product.price_per_hour_formatted }}</span> / hour · billed hourly,
                    cancel anytime
                </p>
            </div>
            <span
                :class="
                    cn(
                        'inline-flex shrink-0 items-center gap-1 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
                        product.in_stock
                            ? 'bg-primary text-primary-foreground group-hover:bg-primary/90'
                            : 'bg-muted text-muted-foreground',
                    )
                "
                aria-hidden="true"
            >
                {{ product.in_stock ? 'Configure' : 'Out of stock' }}
                <ArrowRight v-if="product.in_stock" class="size-4 transition-transform group-hover:translate-x-0.5" />
            </span>
        </div>
    </article>
</template>
