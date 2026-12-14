<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { AlertTriangle, ArrowLeft, Cpu, HardDrive, MemoryStick, Rocket } from '@lucide/vue';
import { computed } from 'vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Separator } from '@/components/ui/separator';
import AppLayout from '@/layouts/AppLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import { selectionQuery } from '@/lib/selection';
import type { Credits, ProductCard, QuoteSummary, Selection } from '@/types';

defineOptions({ layout: AppLayout });

interface Costs {
    first_hour_formatted: string;
    due_now: Credits;
    due_now_formatted: string;
    required_formatted: string;
    balance_formatted: string;
    balance_after_formatted: string;
    can_afford: boolean;
    shortfall_formatted: string | null;
}

const props = defineProps<{
    product: ProductCard;
    game: string;
    selection: Selection;
    selection_error: string | null;
    quote: QuoteSummary | null;
    costs: Costs | null;
    default_name: string;
    order_key: string;
}>();

const form = useForm({
    name: props.default_name,
    order_key: props.order_key,
    options: props.selection.options,
    addons: props.selection.addons,
});

const errors = form.errors as Record<string, string | undefined>;

const planHref = computed(() => {
    const query = selectionQuery(props.selection);

    return `/store/${props.product.category_slug}/${props.product.slug}${query === '' ? '' : `?${query}`}`;
});

const orderable = computed(() => props.quote !== null && props.costs?.can_afford === true);

function submit() {
    form.post(`/checkout/${props.product.slug}`, { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Checkout" description="Review your server before it's deployed." />

    <Alert v-if="selection_error" variant="destructive" class="mb-6">
        <AlertTriangle />
        <AlertTitle>This configuration can't be ordered</AlertTitle>
        <AlertDescription>{{ selection_error }}</AlertDescription>
    </Alert>

    <form class="grid gap-6 lg:grid-cols-[1fr_24rem]" @submit.prevent="submit">
        <div class="flex flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>{{ product.name }}</CardTitle>
                    <CardDescription>{{ game }}</CardDescription>
                </CardHeader>
                <CardContent class="grid gap-3 text-sm sm:grid-cols-3">
                    <div class="flex items-center gap-2">
                        <MemoryStick class="size-4 text-primary" />
                        {{ formatMemory(quote?.limits.memory_mb ?? product.memory_mb) }} RAM
                    </div>
                    <div class="flex items-center gap-2">
                        <Cpu class="size-4 text-primary" />
                        {{ formatCpu(quote?.limits.cpu_percent ?? product.cpu_percent) }}
                    </div>
                    <div class="flex items-center gap-2">
                        <HardDrive class="size-4 text-primary" />
                        {{ formatMemory(quote?.limits.disk_mb ?? product.disk_mb) }} disk
                    </div>
                </CardContent>
                <template v-if="quote">
                    <Separator />
                    <CardContent class="pt-4">
                        <ul class="flex flex-col gap-2 text-sm">
                            <li v-for="line in quote.lines" :key="line.label" class="flex justify-between gap-4">
                                <span class="text-muted-foreground">
                                    {{ line.label }}
                                    <span v-if="line.detail" class="font-medium text-foreground">{{
                                        line.detail
                                    }}</span>
                                </span>
                                <span class="tabular-nums">{{ line.monthly_formatted }} / mo</span>
                            </li>
                        </ul>
                    </CardContent>
                </template>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Server name</CardTitle>
                    <CardDescription>Shown in your dashboard. You can rename it later.</CardDescription>
                </CardHeader>
                <CardContent class="grid gap-2">
                    <Label for="name" class="sr-only">Server name</Label>
                    <Input id="name" v-model="form.name" maxlength="64" required />
                    <InputError :message="errors.name" />
                    <InputError :message="errors.selection" />
                </CardContent>
            </Card>
        </div>

        <Card class="h-fit">
            <CardHeader>
                <CardTitle>Order summary</CardTitle>
                <CardDescription>Credits are charged hourly, an hour ahead, while the server exists.</CardDescription>
            </CardHeader>
            <CardContent v-if="quote && costs" class="flex flex-col gap-3 text-sm">
                <div class="flex justify-between">
                    <span class="text-muted-foreground">Per month</span>
                    <span class="tabular-nums">{{ quote.monthly_formatted }}</span>
                </div>
                <div class="flex justify-between">
                    <span class="text-muted-foreground">First hour</span>
                    <span class="tabular-nums">{{ costs.first_hour_formatted }}</span>
                </div>
                <div v-if="quote.setup_fee > 0" class="flex justify-between">
                    <span class="text-muted-foreground">Setup fee</span>
                    <span class="tabular-nums">{{ quote.setup_fee_formatted }}</span>
                </div>
                <Separator />
                <div class="flex justify-between font-medium">
                    <span>Charged now</span>
                    <span class="tabular-nums">{{ costs.due_now_formatted }}</span>
                </div>
                <div class="flex justify-between">
                    <span class="text-muted-foreground">Your balance</span>
                    <span class="tabular-nums">{{ costs.balance_formatted }}</span>
                </div>
                <div class="flex justify-between">
                    <span class="text-muted-foreground">Balance afterwards</span>
                    <span class="tabular-nums">{{ costs.balance_after_formatted }}</span>
                </div>
                <Alert v-if="!costs.can_afford" variant="destructive">
                    <AlertTriangle />
                    <AlertTitle>Not enough credits</AlertTitle>
                    <AlertDescription>
                        Ordering needs a balance of {{ costs.required_formatted }} credits. You need
                        {{ costs.shortfall_formatted }} more.
                    </AlertDescription>
                </Alert>
            </CardContent>
            <CardFooter class="flex flex-col gap-2">
                <Button type="submit" class="w-full" :disabled="!orderable || form.processing">
                    <Rocket /> {{ form.processing ? 'Ordering…' : 'Order server' }}
                </Button>
                <Button variant="ghost" class="w-full" as-child>
                    <Link :href="planHref"><ArrowLeft /> Back to the plan</Link>
                </Button>
            </CardFooter>
        </Card>
    </form>
</template>
