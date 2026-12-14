<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { AlertTriangle, ArrowLeft, ArrowRight, Clock, Rocket, Undo2, Wallet, Zap } from '@lucide/vue';
import { computed } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import InputError from '@/components/InputError.vue';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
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
    game_image: string | null;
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

const specs = computed(() => {
    const limits = props.quote?.limits;

    return [
        { label: 'Memory', value: formatMemory(limits?.memory_mb ?? props.product.memory_mb) },
        { label: 'CPU', value: formatCpu(limits?.cpu_percent ?? props.product.cpu_percent) },
        { label: 'Storage', value: formatMemory(limits?.disk_mb ?? props.product.disk_mb) },
        { label: 'Ports', value: String(limits?.port_limit ?? props.product.ports) },
        { label: 'Backups', value: String(limits?.backup_limit ?? props.product.backups) },
    ];
});

/** The quote's first line is the plan itself, shown in the header; the rest are the choices made. */
const choices = computed(() => props.quote?.lines.slice(1) ?? []);

const promises = [
    { icon: Zap, text: 'Installs automatically, usually within minutes.' },
    { icon: Clock, text: 'Billed by the hour from your credits, an hour ahead.' },
    { icon: Undo2, text: 'Cancel any time and get unused prepaid time back.' },
];

function submit() {
    form.post(`/checkout/${props.product.slug}`, { preserveScroll: true });
}
</script>

<template>
    <div class="mx-auto w-full max-w-6xl">
        <Link
            :href="planHref"
            class="inline-flex items-center gap-1.5 text-sm text-muted-foreground transition-colors hover:text-foreground"
        >
            <ArrowLeft class="size-4" /> Back to {{ product.name }}
        </Link>
        <h1 class="mt-3 text-2xl font-semibold tracking-tight">Review your order</h1>
        <p class="mt-1 text-sm text-muted-foreground">Check the details, name your server and deploy it.</p>

        <Alert v-if="selection_error" variant="destructive" class="mt-6">
            <AlertTriangle />
            <AlertTitle>This configuration can't be ordered</AlertTitle>
            <AlertDescription>{{ selection_error }}</AlertDescription>
        </Alert>

        <form class="mt-8 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_22rem]" @submit.prevent="submit">
            <div class="flex min-w-0 flex-col gap-6">
                <section aria-labelledby="plan-title" class="overflow-hidden rounded-xl border bg-card">
                    <div class="relative isolate flex min-h-36 items-end p-5 sm:min-h-44 sm:p-6">
                        <img
                            v-if="game_image"
                            :src="game_image"
                            alt=""
                            class="absolute inset-0 -z-2 size-full object-cover"
                        />
                        <div
                            class="absolute inset-0 -z-1 bg-linear-to-t from-card via-card/85 to-card/20"
                            aria-hidden="true"
                        />
                        <div class="flex min-w-0 items-center gap-4">
                            <CategoryIcon :icon="product.category_icon" class="size-12 shrink-0 rounded-lg border" />
                            <div class="min-w-0">
                                <p class="text-sm text-secondary-foreground">{{ game }}</p>
                                <h2 id="plan-title" class="truncate text-xl font-semibold tracking-tight">
                                    {{ product.name }}
                                </h2>
                            </div>
                        </div>
                    </div>
                    <dl class="grid grid-cols-2 border-t sm:grid-cols-5">
                        <div
                            v-for="spec in specs"
                            :key="spec.label"
                            class="flex flex-col-reverse gap-0.5 border-b px-5 py-4 even:border-l last:border-b-0 sm:border-b-0 sm:border-l sm:first:border-l-0 sm:even:border-l [&:last-child:nth-child(odd)]:col-span-2 sm:[&:last-child:nth-child(odd)]:col-span-1"
                        >
                            <dt class="text-xs text-muted-foreground">{{ spec.label }}</dt>
                            <dd class="text-base font-semibold tabular-nums">{{ spec.value }}</dd>
                        </div>
                    </dl>
                </section>

                <section v-if="choices.length > 0" aria-labelledby="config-title" class="rounded-xl border bg-card">
                    <div class="flex items-center justify-between gap-4 px-5 pt-5 sm:px-6">
                        <h2 id="config-title" class="font-semibold">Configuration</h2>
                        <Link
                            :href="planHref"
                            class="text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
                        >
                            Change
                        </Link>
                    </div>
                    <ul class="mt-3 divide-y px-5 pb-2 sm:px-6">
                        <li
                            v-for="line in choices"
                            :key="line.label"
                            class="flex items-baseline justify-between gap-4 py-3 text-sm"
                        >
                            <span class="min-w-0 text-muted-foreground">{{ line.label }}</span>
                            <span class="flex min-w-0 items-baseline gap-3 text-right">
                                <span class="font-medium">{{ line.detail ?? 'Added' }}</span>
                                <span
                                    class="w-24 shrink-0 text-xs tabular-nums"
                                    :class="line.monthly > 0 ? 'text-foreground' : 'text-muted-foreground'"
                                >
                                    {{ line.monthly > 0 ? `+${line.monthly_formatted} / mo` : 'Included' }}
                                </span>
                            </span>
                        </li>
                    </ul>
                </section>

                <section aria-labelledby="name-title" class="rounded-xl border bg-card p-5 sm:p-6">
                    <Label id="name-title" for="name" class="font-semibold">Server name</Label>
                    <p class="mt-1 text-sm text-muted-foreground">Shown in your dashboard. You can rename it later.</p>
                    <Input id="name" v-model="form.name" maxlength="64" required class="mt-4 max-w-md" />
                    <InputError class="mt-2" :message="errors.name" />
                    <InputError class="mt-2" :message="errors.selection" />
                </section>
            </div>

            <aside class="flex flex-col gap-4 lg:sticky lg:top-20" aria-labelledby="summary-title">
                <section class="rounded-xl border bg-card">
                    <div class="p-5 sm:p-6">
                        <h2 id="summary-title" class="text-sm font-medium text-muted-foreground">Order summary</h2>
                        <template v-if="quote">
                            <p class="mt-2 flex items-baseline gap-2">
                                <span class="text-4xl font-semibold tracking-tight tabular-nums">{{
                                    quote.monthly_formatted
                                }}</span>
                                <span class="text-sm text-muted-foreground">credits / month</span>
                            </p>
                            <p class="mt-1 text-sm text-muted-foreground">
                                <span class="tabular-nums">{{ quote.hourly_formatted }}</span> credits an hour
                            </p>
                        </template>
                    </div>

                    <dl v-if="quote && costs" class="flex flex-col gap-2.5 border-t px-5 py-4 text-sm sm:px-6">
                        <div class="flex justify-between gap-4">
                            <dt class="text-muted-foreground">First hour</dt>
                            <dd class="tabular-nums">{{ costs.first_hour_formatted }}</dd>
                        </div>
                        <div v-if="quote.setup_fee > 0" class="flex justify-between gap-4">
                            <dt class="text-muted-foreground">One-time setup fee</dt>
                            <dd class="tabular-nums">{{ quote.setup_fee_formatted }}</dd>
                        </div>
                        <div class="flex justify-between gap-4 font-semibold">
                            <dt>Charged now</dt>
                            <dd class="tabular-nums">{{ costs.due_now_formatted }}</dd>
                        </div>
                    </dl>

                    <div v-if="costs" class="border-t px-5 py-4 sm:px-6">
                        <p class="flex items-center gap-2 text-sm text-muted-foreground">
                            <Wallet class="size-4" aria-hidden="true" /> Your balance
                        </p>
                        <p class="mt-1 flex items-center gap-2 text-sm tabular-nums">
                            <span>{{ costs.balance_formatted }}</span>
                            <ArrowRight class="size-3.5 text-muted-foreground" aria-label="after ordering" />
                            <span :class="costs.can_afford ? 'font-semibold' : 'font-semibold text-destructive'">{{
                                costs.balance_after_formatted
                            }}</span>
                            <span class="text-muted-foreground">credits</span>
                        </p>
                    </div>

                    <div class="flex flex-col gap-3 border-t p-5 sm:p-6">
                        <Alert v-if="costs && !costs.can_afford" variant="destructive">
                            <AlertTriangle />
                            <AlertTitle>Not enough credits</AlertTitle>
                            <AlertDescription>
                                Ordering needs a balance of {{ costs.required_formatted }} credits, so you need
                                {{ costs.shortfall_formatted }} more.
                            </AlertDescription>
                        </Alert>
                        <Button v-if="costs && !costs.can_afford" size="lg" class="w-full" as-child>
                            <Link href="/billing"><Wallet /> Add credits</Link>
                        </Button>
                        <Button v-else type="submit" size="lg" class="w-full" :disabled="!orderable || form.processing">
                            <Rocket /> {{ form.processing ? 'Deploying…' : 'Deploy server' }}
                        </Button>
                    </div>
                </section>

                <ul class="flex flex-col gap-2.5 px-1 text-sm text-muted-foreground">
                    <li v-for="promise in promises" :key="promise.text" class="flex gap-2.5">
                        <component :is="promise.icon" class="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                        {{ promise.text }}
                    </li>
                </ul>
            </aside>
        </form>
    </div>
</template>
