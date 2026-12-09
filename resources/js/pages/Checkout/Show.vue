<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Cpu, HardDrive, MemoryStick, ShoppingCart } from '@lucide/vue';

import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Separator } from '@/components/ui/separator';
import AppLayout from '@/layouts/AppLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { ProductCard } from '@/types';

defineOptions({ layout: AppLayout });

defineProps<{ product: ProductCard }>();
</script>

<template>
    <PageHeader title="Checkout" description="Review your server before it's deployed." />

    <div class="grid gap-6 lg:grid-cols-[1fr_22rem]">
        <Card>
            <CardHeader>
                <CardTitle>{{ product.name }}</CardTitle>
                <CardDescription>{{ product.short_description ?? 'Game server plan' }}</CardDescription>
            </CardHeader>
            <CardContent class="grid gap-3 text-sm sm:grid-cols-3">
                <div class="flex items-center gap-2">
                    <MemoryStick class="size-4 text-primary" /> {{ formatMemory(product.memory_mb) }} RAM
                </div>
                <div class="flex items-center gap-2">
                    <Cpu class="size-4 text-primary" /> {{ formatCpu(product.cpu_percent) }}
                </div>
                <div class="flex items-center gap-2">
                    <HardDrive class="size-4 text-primary" /> {{ formatMemory(product.disk_mb) }}
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle class="flex items-center gap-2"><ShoppingCart class="size-4" /> Order summary</CardTitle>
            </CardHeader>
            <CardContent class="flex flex-col gap-3 text-sm">
                <div class="flex justify-between">
                    <span class="text-muted-foreground">Plan</span>
                    <span class="tabular-nums">{{ product.price_per_month_formatted }} / mo</span>
                </div>
                <Separator />
                <p class="text-xs text-muted-foreground">
                    Credits are charged hourly while the server exists. Checkout is coming soon.
                </p>
            </CardContent>
            <CardFooter class="flex flex-col gap-2">
                <Button class="w-full" disabled>Deploy server</Button>
                <Button variant="ghost" class="w-full" as-child>
                    <Link :href="`/store/${product.category_slug}/${product.slug}`">Back to plan</Link>
                </Button>
            </CardFooter>
        </Card>
    </div>
</template>
