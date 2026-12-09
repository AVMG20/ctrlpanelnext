<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Archive, Cpu, Database, HardDrive, MemoryStick, Minus, Network, Plus, Repeat } from '@lucide/vue';
import { computed, reactive } from 'vue';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { formatCpu, formatCredits, formatMemory } from '@/lib/credits';
import type { Credits, ProductCard } from '@/types';

defineOptions({ layout: StoreLayout });

interface OptionValue {
    id: number;
    label: string;
    value: string;
    price_per_month: Credits;
    price_per_month_formatted: string;
    is_default: boolean;
}

interface ProductOption {
    id: number;
    name: string;
    description: string | null;
    type: 'select' | 'radio';
    required: boolean;
    values: OptionValue[];
}

interface Addon {
    id: number;
    name: string;
    description: string | null;
    resource: string;
    amount: number;
    price_per_month: Credits;
    price_per_month_formatted: string;
    max_quantity: number;
}

const props = defineProps<{
    category: { name: string; slug: string };
    product: ProductCard & {
        content_before: string | null;
        content_after: string | null;
        setup_fee: Credits;
        setup_fee_formatted: string;
        swap_mb: number;
        ports: number;
        backups: number;
        databases: number | null;
        options: ProductOption[];
        addons: Addon[];
        in_stock?: boolean;
    };
}>();

const selected = reactive<Record<number, string>>(
    Object.fromEntries(
        props.product.options.map((option) => {
            const value = option.values.find((candidate) => candidate.is_default) ?? option.values[0];

            return [option.id, value ? String(value.id) : ''];
        }),
    ),
);

const quantities = reactive<Record<number, number>>(
    Object.fromEntries(props.product.addons.map((addon) => [addon.id, 0])),
);

// Display-only estimate in integer units; the server computes the authoritative quote at checkout...
const estimate = computed<Credits>(() => {
    const options = props.product.options.reduce((total, option) => {
        const value = option.values.find((candidate) => String(candidate.id) === selected[option.id]);

        return total + (value?.price_per_month ?? 0);
    }, 0);
    const addons = props.product.addons.reduce(
        (total, addon) => total + addon.price_per_month * (quantities[addon.id] ?? 0),
        0,
    );

    return props.product.price_per_month + options + addons;
});

function step(addon: Addon, delta: number) {
    quantities[addon.id] = Math.min(addon.max_quantity, Math.max(0, (quantities[addon.id] ?? 0) + delta));
}

const specs = computed(() => [
    { icon: MemoryStick, label: 'Memory', value: formatMemory(props.product.memory_mb) },
    { icon: Cpu, label: 'CPU', value: formatCpu(props.product.cpu_percent) },
    { icon: HardDrive, label: 'Storage', value: formatMemory(props.product.disk_mb) },
    { icon: Repeat, label: 'Swap', value: formatMemory(props.product.swap_mb) },
    { icon: Network, label: 'Ports', value: String(props.product.ports) },
    { icon: Archive, label: 'Backup slots', value: String(props.product.backups) },
    {
        icon: Database,
        label: 'Databases',
        value: props.product.databases === null ? 'Unlimited' : String(props.product.databases),
    },
]);
</script>

<template>
    <div class="mx-auto max-w-7xl px-4 py-10 sm:px-6">
        <nav class="text-sm text-muted-foreground">
            <Link href="/" class="hover:text-foreground">Store</Link>
            <span class="mx-2">/</span>
            <Link :href="`/store/${category.slug}`" class="hover:text-foreground">{{ category.name }}</Link>
            <span class="mx-2">/</span>
            <span class="text-foreground">{{ product.name }}</span>
        </nav>

        <div class="mt-6 grid gap-8 lg:grid-cols-[1fr_22rem]">
            <div class="flex flex-col gap-8">
                <div>
                    <div class="flex flex-wrap items-center gap-3">
                        <h1 class="text-3xl font-bold tracking-tight">{{ product.name }}</h1>
                        <Badge v-if="product.badge">{{ product.badge }}</Badge>
                    </div>
                    <p v-if="product.short_description" class="mt-2 text-muted-foreground">
                        {{ product.short_description }}
                    </p>
                </div>

                <div v-if="product.content_before" class="store-content" v-html="product.content_before" />

                <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                    <div v-for="spec in specs" :key="spec.label" class="rounded-lg border bg-card p-3">
                        <component :is="spec.icon" class="size-4 text-primary" />
                        <p class="mt-2 text-xs text-muted-foreground">{{ spec.label }}</p>
                        <p class="font-medium tabular-nums">{{ spec.value }}</p>
                    </div>
                </div>

                <Card v-if="product.options.length > 0">
                    <CardHeader>
                        <CardTitle>Configure</CardTitle>
                        <CardDescription
                            >Choose how your server is set up. You can change some of this later.</CardDescription
                        >
                    </CardHeader>
                    <CardContent class="flex flex-col gap-6">
                        <div v-for="option in product.options" :key="option.id" class="flex flex-col gap-2">
                            <Label
                                >{{ option.name }}<span v-if="option.required" class="text-destructive">*</span></Label
                            >
                            <p v-if="option.description" class="text-sm text-muted-foreground">
                                {{ option.description }}
                            </p>
                            <Select v-if="option.type === 'select'" v-model="selected[option.id]">
                                <SelectTrigger class="w-full sm:w-72"
                                    ><SelectValue placeholder="Select…"
                                /></SelectTrigger>
                                <SelectContent>
                                    <SelectItem
                                        v-for="value in option.values"
                                        :key="value.id"
                                        :value="String(value.id)"
                                    >
                                        {{ value.label }}
                                        <span v-if="value.price_per_month > 0" class="text-muted-foreground">
                                            (+{{ value.price_per_month_formatted }})
                                        </span>
                                    </SelectItem>
                                </SelectContent>
                            </Select>
                            <RadioGroup v-else v-model="selected[option.id]" class="grid gap-2 sm:grid-cols-2">
                                <Label
                                    v-for="value in option.values"
                                    :key="value.id"
                                    class="flex cursor-pointer items-center gap-3 rounded-lg border p-3 font-normal has-[[data-state=checked]]:border-primary has-[[data-state=checked]]:bg-primary/5"
                                >
                                    <RadioGroupItem :value="String(value.id)" />
                                    <span class="flex-1">{{ value.label }}</span>
                                    <span
                                        v-if="value.price_per_month > 0"
                                        class="text-xs text-muted-foreground tabular-nums"
                                    >
                                        +{{ value.price_per_month_formatted }}
                                    </span>
                                </Label>
                            </RadioGroup>
                        </div>
                    </CardContent>
                </Card>

                <Card v-if="product.addons.length > 0">
                    <CardHeader>
                        <CardTitle>Add-ons</CardTitle>
                        <CardDescription>Extra resources, billed monthly alongside your plan.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col divide-y">
                        <div
                            v-for="addon in product.addons"
                            :key="addon.id"
                            class="flex items-center gap-4 py-3 first:pt-0 last:pb-0"
                        >
                            <div class="min-w-0 flex-1">
                                <p class="font-medium">{{ addon.name }}</p>
                                <p class="text-sm text-muted-foreground">
                                    {{ addon.description ?? `+${addon.amount} ${addon.resource}` }} ·
                                    {{ addon.price_per_month_formatted }} / month each
                                </p>
                            </div>
                            <div class="flex items-center gap-1">
                                <Button
                                    variant="outline"
                                    size="icon-sm"
                                    :disabled="quantities[addon.id] === 0"
                                    aria-label="Remove one"
                                    @click="step(addon, -1)"
                                >
                                    <Minus />
                                </Button>
                                <span class="w-8 text-center tabular-nums">{{ quantities[addon.id] }}</span>
                                <Button
                                    variant="outline"
                                    size="icon-sm"
                                    :disabled="quantities[addon.id] >= addon.max_quantity"
                                    aria-label="Add one"
                                    @click="step(addon, 1)"
                                >
                                    <Plus />
                                </Button>
                            </div>
                        </div>
                    </CardContent>
                </Card>

                <div v-if="product.content_after" class="store-content" v-html="product.content_after" />
            </div>

            <aside class="lg:sticky lg:top-24 lg:self-start">
                <Card class="glow-primary">
                    <CardHeader>
                        <CardTitle>Summary</CardTitle>
                        <CardDescription>Billed hourly from your credit balance.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col gap-4">
                        <div>
                            <span class="font-heading text-3xl font-semibold tabular-nums">{{
                                formatCredits(estimate)
                            }}</span>
                            <span class="ml-1 text-sm text-muted-foreground">credits / month</span>
                        </div>
                        <p v-if="product.setup_fee > 0" class="text-sm text-muted-foreground">
                            One-time setup fee:
                            <span class="text-foreground tabular-nums">{{ product.setup_fee_formatted }}</span> credits
                        </p>
                        <Separator />
                        <Button v-if="product.in_stock === false" size="lg" class="w-full" disabled
                            >Out of stock</Button
                        >
                        <Button v-else size="lg" as-child class="w-full">
                            <Link :href="`/checkout/${product.slug}`">Continue to checkout</Link>
                        </Button>
                        <p class="text-center text-xs text-muted-foreground">Final price is confirmed at checkout.</p>
                    </CardContent>
                </Card>
            </aside>
        </div>
    </div>
</template>
