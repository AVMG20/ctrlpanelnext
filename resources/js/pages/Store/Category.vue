<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowRight, EyeOff, PackageOpen } from '@lucide/vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import EmptyState from '@/components/EmptyState.vue';
import RichContent from '@/components/RichContent.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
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

function specs(product: ProductCardData) {
    return [
        { label: 'Memory', value: formatMemory(product.memory_mb) },
        { label: 'CPU', value: formatCpu(product.cpu_percent) },
        { label: 'Storage', value: formatMemory(product.disk_mb) },
        { label: 'Ports', value: String(product.ports) },
        { label: 'Backups', value: String(product.backups) },
    ];
}
</script>

<template>
    <section
        :class="
            cn(
                'relative flex flex-col justify-end overflow-hidden border-b-2',
                category.image_url ? 'isolate min-h-112' : 'bg-card',
            )
        "
    >
        <template v-if="category.image_url">
            <div
                class="screen absolute inset-0 -z-1 before:absolute before:inset-0 before:z-1 before:bg-linear-to-r before:from-background before:via-background/85 before:to-background/10"
            >
                <img
                    :src="category.image_url"
                    alt=""
                    width="1600"
                    height="900"
                    fetchpriority="high"
                    class="size-full object-cover"
                />
            </div>
        </template>
        <div class="shell relative z-2 py-12 lg:py-16">
            <nav aria-label="Breadcrumb" class="text-sm font-bold text-secondary-foreground">
                <Link href="/" class="underline decoration-answer decoration-2 underline-offset-4 hover:text-foreground"
                    >Store</Link
                >
                <span class="mx-2" aria-hidden="true">/</span>
                <span class="text-foreground" aria-current="page">{{ category.name }}</span>
            </nav>
            <div class="mt-6 flex items-center gap-5">
                <CategoryIcon
                    :icon="category.icon"
                    class="size-14 shrink-0 rounded-md border-2 border-foreground sm:size-16"
                />
                <h1 class="display-line max-w-[22ch] text-display-s">{{ category.name }}</h1>
            </div>
            <p v-if="category.description" class="mt-5 max-w-[52ch] text-lead text-secondary-foreground">
                {{ category.description }}
            </p>
        </div>
    </section>

    <div class="shell flex flex-col gap-16 pt-24 md:pt-30">
        <Alert v-if="!category.is_visible" class="border-2 border-warning bg-card">
            <EyeOff class="text-warning" />
            <AlertDescription>This category is hidden. Only admins can see this preview.</AlertDescription>
        </Alert>

        <RichContent :html="category.content_before" class="max-w-3xl" />

        <table v-if="products.length > 0" class="w-full border-collapse text-left max-md:block">
            <caption class="sr-only">
                {{ category.name }}
                plans
            </caption>
            <thead class="max-md:hidden">
                <tr class="border-b-2 text-sm text-muted-foreground">
                    <th scope="col" class="py-3 pr-4 font-bold">Plan</th>
                    <th scope="col" class="px-4 py-3 font-bold">Memory</th>
                    <th scope="col" class="px-4 py-3 font-bold">CPU</th>
                    <th scope="col" class="px-4 py-3 font-bold">Storage</th>
                    <th scope="col" class="px-4 py-3 font-bold">Ports</th>
                    <th scope="col" class="px-4 py-3 font-bold">Backups</th>
                    <th scope="col" class="px-4 py-3 text-right font-bold">Per month</th>
                    <th scope="col" class="py-3 pl-4"><span class="sr-only">Configure</span></th>
                </tr>
            </thead>
            <tbody class="max-md:block">
                <tr
                    v-for="product in products"
                    :key="product.id"
                    :class="
                        cn(
                            'group relative border-b transition-colors duration-(--dur-micro) ease-out max-md:grid max-md:grid-cols-3 max-md:gap-x-4 max-md:gap-y-4 max-md:py-6',
                            product.in_stock ? 'hover:bg-secondary focus-within:bg-secondary' : 'opacity-75',
                        )
                    "
                >
                    <th
                        scope="row"
                        class="py-6 pr-4 text-left align-middle font-normal max-md:col-span-3 max-md:p-0 md:pl-3"
                    >
                        <span class="flex flex-wrap items-center gap-3">
                            <Link
                                :href="`/store/${product.category_slug}/${product.slug}`"
                                class="text-title leading-tight font-black outline-none after:absolute after:inset-0"
                            >
                                {{ product.name }}
                            </Link>
                            <Badge v-if="!product.in_stock" variant="outline" class="rounded-none border-2 font-bold"
                                >Sold out</Badge
                            >
                            <Badge
                                v-else-if="product.badge"
                                class="rounded-none border-2 border-foreground font-bold"
                                >{{ product.badge }}</Badge
                            >
                        </span>
                        <span
                            v-if="product.short_description"
                            class="mt-1 block max-w-[40ch] text-sm text-muted-foreground"
                        >
                            {{ product.short_description }}
                        </span>
                    </th>
                    <td
                        v-for="spec in specs(product)"
                        :key="spec.label"
                        :data-label="spec.label"
                        class="px-4 py-6 align-middle font-bold whitespace-nowrap tabular-nums max-md:p-0 max-md:before:block max-md:before:text-xs max-md:before:font-normal max-md:before:content-[attr(data-label)]"
                    >
                        {{ spec.value }}
                    </td>
                    <td
                        class="px-4 py-6 text-right align-middle whitespace-nowrap max-md:col-span-3 max-md:p-0 max-md:text-left"
                    >
                        <span class="figure text-figure">{{ product.price_per_month_formatted }}</span>
                        <span class="block text-sm font-bold">credits / mo</span>
                        <span class="block text-sm text-muted-foreground tabular-nums"
                            >{{ product.price_per_hour_formatted }} an hour</span
                        >
                    </td>
                    <td class="py-6 pr-3 pl-4 text-right align-middle max-md:hidden">
                        <span
                            v-if="product.in_stock"
                            class="inline-flex h-11 items-center gap-2 rounded-lg border-2 border-foreground px-4 text-sm font-bold whitespace-nowrap transition-colors group-hover:bg-primary group-hover:text-primary-foreground"
                            aria-hidden="true"
                        >
                            Configure <ArrowRight class="size-4" />
                        </span>
                    </td>
                </tr>
            </tbody>
        </table>
        <EmptyState
            v-else
            :icon="PackageOpen"
            :title="`No ${category.name} plans yet`"
            description="Plans for this game will appear here as soon as they are published."
        >
            <Button variant="press-quiet" as-child><Link href="/">Browse other games</Link></Button>
        </EmptyState>

        <RichContent :html="category.content_after" class="max-w-3xl" />
    </div>
</template>
