<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import {
    Archive,
    ArrowRight,
    Check,
    Cpu,
    EyeOff,
    HardDrive,
    LoaderCircle,
    MemoryStick,
    Minus,
    Network,
    PackageX,
    Plus,
    Repeat,
    TriangleAlert,
} from '@lucide/vue';
import { useDebounceFn } from '@vueuse/core';
import { computed, reactive, ref, watch } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import RichContent from '@/components/RichContent.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import { describeAddon } from '@/lib/resources';
import { checkoutUrl, selectionQuery } from '@/lib/selection';
import { cn } from '@/lib/utils';
import type { AddonDisplay, AddonResource, Credits, OptionKind, ProductCard, QuoteSummary, Selection } from '@/types';

defineOptions({ layout: StoreLayout });

interface OptionValue {
    id: number;
    label: string;
    price_per_month: Credits;
    price_per_month_formatted: string;
    is_default: boolean;
}

interface ProductOption {
    id: number;
    name: string;
    description: string | null;
    type: OptionKind;
    required: boolean;
    values: OptionValue[];
}

interface Addon {
    id: number;
    name: string;
    description: string | null;
    resource: AddonResource;
    amount: number;
    display: AddonDisplay;
    price_per_month: Credits;
    price_per_month_formatted: string;
    max_quantity: number;
}

const props = defineProps<{
    category: { name: string; slug: string; icon: string | null; image_url: string | null };
    product: ProductCard & {
        content_before: string | null;
        content_after: string | null;
        setup_fee: Credits;
        setup_fee_formatted: string;
        swap_mb: number;
        options: ProductOption[];
        addons: Addon[];
    };
    selection: Selection;
    selection_error: string | null;
    quote: QuoteSummary | null;
    is_preview: boolean;
}>();

const NONE = 'none';

const chosen = reactive<Selection>(copy(props.selection));
const loading = ref(false);

watch(
    () => props.selection,
    (selection) => {
        if (props.selection_error) {
            Object.assign(chosen, copy(selection));
        }
    },
);

function copy(selection: Selection): Selection {
    return { options: { ...selection.options }, addons: { ...selection.addons } };
}

const requote = useDebounceFn(() => {
    router.get(
        `${window.location.pathname}?${selectionQuery(chosen)}`,
        {},
        {
            only: ['quote', 'selection', 'selection_error'],
            preserveState: true,
            preserveScroll: true,
            replace: true,
            onStart: () => (loading.value = true),
            onFinish: () => (loading.value = false),
        },
    );
}, 150);

function choose(option: ProductOption, value: string) {
    if (value === NONE) {
        delete chosen.options[option.id];
    } else {
        chosen.options[option.id] = Number(value);
    }

    requote();
}

function chosenValue(option: ProductOption): string {
    const value = chosen.options[option.id];

    return value === undefined ? NONE : String(value);
}

function offersNone(option: ProductOption): boolean {
    return !option.required && !option.values.some((value) => value.is_default);
}

/** A toggle switches between its first value (off) and its second (on); otherwise it's shown as cards. */
function isToggle(option: ProductOption): boolean {
    return option.type === 'toggle' && option.values.length === 2;
}

function isOn(option: ProductOption): boolean {
    return chosen.options[option.id] === option.values[1].id;
}

function toggle(option: ProductOption, on: boolean) {
    choose(option, String(option.values[on ? 1 : 0].id));
}

function quantity(addon: Addon): number {
    return chosen.addons[addon.id] ?? 0;
}

function step(addon: Addon, delta: number) {
    setQuantity(addon, quantity(addon) + delta);
}

function setQuantity(addon: Addon, wanted: number) {
    const next = Math.min(addon.max_quantity, Math.max(0, wanted));

    if (next === 0) {
        delete chosen.addons[addon.id];
    } else {
        chosen.addons[addon.id] = next;
    }

    requote();
}

const specs = computed(() => [
    { icon: MemoryStick, label: 'Memory', value: formatMemory(props.product.memory_mb) },
    { icon: Cpu, label: 'CPU', value: formatCpu(props.product.cpu_percent) },
    { icon: HardDrive, label: 'Storage', value: formatMemory(props.product.disk_mb) },
    ...(props.product.swap_mb > 0 ? [{ icon: Repeat, label: 'Swap', value: formatMemory(props.product.swap_mb) }] : []),
    { icon: Network, label: 'Ports', value: String(props.product.ports) },
    { icon: Archive, label: 'Backup slots', value: String(props.product.backups) },
]);

const resources = computed(() => {
    const limits = props.quote?.limits;

    if (!limits) {
        return [];
    }

    return [
        { label: 'Memory', value: formatMemory(limits.memory_mb) },
        { label: 'CPU', value: formatCpu(limits.cpu_percent) },
        { label: 'Storage', value: formatMemory(limits.disk_mb) },
        { label: 'Ports', value: String(limits.port_limit) },
        { label: 'Backup slots', value: String(limits.backup_limit) },
    ];
});

const orderable = computed(() => props.product.in_stock && !props.is_preview && props.quote !== null);
const checkoutHref = computed(() => checkoutUrl(props.product.slug, chosen));
</script>

<template>
    <div class="mx-auto max-w-7xl px-4 pt-10 pb-28 sm:px-6 lg:pb-16">
        <nav aria-label="Breadcrumb" class="text-sm text-muted-foreground">
            <Link href="/" class="hover:text-foreground">Store</Link>
            <span class="mx-2" aria-hidden="true">/</span>
            <Link :href="`/store/${category.slug}`" class="hover:text-foreground">{{ category.name }}</Link>
            <span class="mx-2" aria-hidden="true">/</span>
            <span class="text-foreground" aria-current="page">{{ product.name }}</span>
        </nav>

        <Alert v-if="is_preview" class="mt-6 border-warning/30 bg-warning/10">
            <EyeOff class="text-warning" />
            <AlertDescription
                >This product isn't listed. Only admins can see this preview, and it can't be ordered.</AlertDescription
            >
        </Alert>

        <div class="mt-6 grid gap-8 lg:grid-cols-[1fr_24rem]">
            <div class="flex min-w-0 flex-col gap-8">
                <header
                    :class="
                        cn(
                            'relative overflow-hidden',
                            category.image_url && 'flex min-h-52 flex-col justify-end rounded-xl border p-6 sm:p-8',
                        )
                    "
                >
                    <template v-if="category.image_url">
                        <img :src="category.image_url" alt="" class="absolute inset-0 size-full object-cover" />
                        <div class="absolute inset-0 bg-linear-to-t from-black/90 via-black/55 to-black/10" />
                    </template>
                    <div class="relative flex items-center gap-4">
                        <CategoryIcon :icon="category.icon" class="size-12 shrink-0 shadow-lg sm:size-14" />
                        <div class="min-w-0">
                            <div class="flex flex-wrap items-center gap-3">
                                <h1
                                    :class="
                                        cn(
                                            'text-3xl font-bold tracking-tight sm:text-4xl',
                                            category.image_url && 'text-white',
                                        )
                                    "
                                >
                                    {{ product.name }}
                                </h1>
                                <Badge v-if="!product.in_stock" variant="outline">Sold out</Badge>
                                <Badge v-else-if="product.badge">{{ product.badge }}</Badge>
                            </div>
                            <p
                                v-if="product.short_description"
                                :class="
                                    cn('mt-1 text-lg', category.image_url ? 'text-white/80' : 'text-muted-foreground')
                                "
                            >
                                {{ product.short_description }}
                            </p>
                        </div>
                    </div>
                </header>

                <RichContent :html="product.content_before" />

                <section aria-labelledby="specs-title">
                    <h2 id="specs-title" class="sr-only">What's included</h2>
                    <dl class="flex flex-wrap gap-3">
                        <div
                            v-for="spec in specs"
                            :key="spec.label"
                            class="min-w-32 flex-1 basis-32 rounded-lg border bg-card p-3"
                        >
                            <component :is="spec.icon" class="size-4 text-primary" aria-hidden="true" />
                            <dt class="mt-2 text-xs text-muted-foreground">{{ spec.label }}</dt>
                            <dd class="font-medium tabular-nums">{{ spec.value }}</dd>
                        </div>
                    </dl>
                </section>

                <Card v-if="product.options.length > 0">
                    <CardHeader>
                        <CardTitle>Configure your server</CardTitle>
                        <CardDescription>Choose how your server is set up.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col gap-7">
                        <template v-for="option in product.options" :key="option.id">
                            <div v-if="isToggle(option)" class="flex items-start justify-between gap-4">
                                <div class="min-w-0">
                                    <Label :for="`option-${option.id}`" class="text-sm font-medium">{{
                                        option.name
                                    }}</Label>
                                    <p v-if="option.description" class="mt-1 text-sm text-muted-foreground">
                                        {{ option.description }}
                                    </p>
                                </div>
                                <div class="flex shrink-0 items-center gap-3">
                                    <span
                                        v-if="option.values[1].price_per_month > 0"
                                        class="text-xs text-muted-foreground tabular-nums"
                                    >
                                        +{{ option.values[1].price_per_month_formatted }} / mo
                                    </span>
                                    <Switch
                                        :id="`option-${option.id}`"
                                        :model-value="isOn(option)"
                                        @update:model-value="(on) => toggle(option, on)"
                                    />
                                </div>
                            </div>
                            <fieldset v-else class="flex flex-col gap-3">
                                <legend class="text-sm font-medium">
                                    {{ option.name }}
                                    <span v-if="!option.required" class="font-normal text-muted-foreground"
                                        >(optional)</span
                                    >
                                </legend>
                                <p v-if="option.description" class="-mt-1 text-sm text-muted-foreground">
                                    {{ option.description }}
                                </p>

                                <Select
                                    v-if="option.type === 'select'"
                                    :model-value="chosenValue(option)"
                                    @update:model-value="(value) => choose(option, String(value))"
                                >
                                    <SelectTrigger class="w-full sm:w-80" :aria-label="option.name">
                                        <SelectValue placeholder="Choose…" />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectItem v-if="offersNone(option)" :value="NONE">None</SelectItem>
                                        <SelectItem
                                            v-for="value in option.values"
                                            :key="value.id"
                                            :value="String(value.id)"
                                        >
                                            {{ value.label }}
                                            <span
                                                v-if="value.price_per_month > 0"
                                                class="text-muted-foreground tabular-nums"
                                            >
                                                +{{ value.price_per_month_formatted }} / mo
                                            </span>
                                        </SelectItem>
                                    </SelectContent>
                                </Select>

                                <div
                                    v-else
                                    role="radiogroup"
                                    :aria-label="option.name"
                                    class="grid gap-2 sm:grid-cols-2 xl:grid-cols-3"
                                >
                                    <button
                                        v-for="value in [
                                            ...(offersNone(option)
                                                ? [
                                                      {
                                                          id: NONE,
                                                          label: 'None',
                                                          price_per_month: 0,
                                                          price_per_month_formatted: '',
                                                      },
                                                  ]
                                                : []),
                                            ...option.values,
                                        ]"
                                        :key="value.id"
                                        type="button"
                                        role="radio"
                                        :aria-checked="chosenValue(option) === String(value.id)"
                                        :class="
                                            cn(
                                                'flex items-center gap-3 rounded-lg border p-3 text-left text-sm transition-colors hover:border-primary/50',
                                                chosenValue(option) === String(value.id) &&
                                                    'border-primary bg-primary/5 ring-1 ring-primary/40',
                                            )
                                        "
                                        @click="choose(option, String(value.id))"
                                    >
                                        <span
                                            :class="
                                                cn(
                                                    'flex size-4 shrink-0 items-center justify-center rounded-full border',
                                                    chosenValue(option) === String(value.id) &&
                                                        'border-primary bg-primary text-primary-foreground',
                                                )
                                            "
                                        >
                                            <Check v-if="chosenValue(option) === String(value.id)" class="size-3" />
                                        </span>
                                        <span class="min-w-0 flex-1 font-medium">{{ value.label }}</span>
                                        <span class="shrink-0 text-xs text-muted-foreground tabular-nums">
                                            {{
                                                value.price_per_month > 0
                                                    ? `+${value.price_per_month_formatted}`
                                                    : 'Included'
                                            }}
                                        </span>
                                    </button>
                                </div>
                            </fieldset>
                        </template>
                    </CardContent>
                </Card>

                <Card v-if="product.addons.length > 0">
                    <CardHeader>
                        <CardTitle>Add-ons</CardTitle>
                        <CardDescription>Extras billed hourly alongside your plan.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col divide-y">
                        <div
                            v-for="addon in product.addons"
                            :key="addon.id"
                            class="flex flex-wrap items-center gap-4 py-3 first:pt-0 last:pb-0"
                        >
                            <div class="min-w-0 flex-1">
                                <p class="font-medium">{{ addon.name }}</p>
                                <p class="text-sm text-muted-foreground">
                                    {{ addon.description ?? describeAddon(addon.resource, addon.amount) }}
                                </p>
                                <p class="mt-0.5 text-xs text-muted-foreground tabular-nums">
                                    {{ addon.price_per_month_formatted }} credits / month<template
                                        v-if="addon.display === 'quantity'"
                                        >&nbsp;each · up to {{ addon.max_quantity }}</template
                                    >
                                </p>
                            </div>
                            <Switch
                                v-if="addon.display === 'toggle'"
                                :model-value="quantity(addon) > 0"
                                :aria-label="addon.name"
                                @update:model-value="(on) => setQuantity(addon, on ? 1 : 0)"
                            />
                            <div
                                v-else
                                class="flex items-center gap-1"
                                role="group"
                                :aria-label="`${addon.name} quantity`"
                            >
                                <Button
                                    variant="outline"
                                    size="icon-sm"
                                    :disabled="quantity(addon) === 0"
                                    :aria-label="`Remove one ${addon.name}`"
                                    @click="step(addon, -1)"
                                >
                                    <Minus />
                                </Button>
                                <output class="w-9 text-center font-medium tabular-nums" aria-live="polite">
                                    {{ quantity(addon) }}
                                </output>
                                <Button
                                    variant="outline"
                                    size="icon-sm"
                                    :disabled="quantity(addon) >= addon.max_quantity"
                                    :aria-label="`Add one ${addon.name}`"
                                    @click="step(addon, 1)"
                                >
                                    <Plus />
                                </Button>
                            </div>
                        </div>
                    </CardContent>
                </Card>

                <RichContent :html="product.content_after" />
            </div>

            <aside class="lg:sticky lg:top-24 lg:self-start" aria-labelledby="summary-title">
                <Card class="glow-primary">
                    <CardHeader>
                        <CardTitle id="summary-title" class="flex items-center justify-between">
                            Order summary
                            <LoaderCircle v-if="loading" class="size-4 animate-spin text-muted-foreground" />
                        </CardTitle>
                        <CardDescription>Billed hourly from your credit balance. Cancel anytime.</CardDescription>
                    </CardHeader>
                    <CardContent :class="cn('flex flex-col gap-4 transition-opacity', loading && 'opacity-60')">
                        <Alert v-if="selection_error" variant="destructive">
                            <TriangleAlert />
                            <AlertDescription>{{ selection_error }}</AlertDescription>
                        </Alert>

                        <template v-if="quote">
                            <ul class="flex flex-col gap-2 text-sm">
                                <li
                                    v-for="(line, index) in quote.lines"
                                    :key="index"
                                    class="flex justify-between gap-3"
                                >
                                    <span class="min-w-0 text-muted-foreground">
                                        {{ line.label }}
                                        <span v-if="line.detail" class="text-foreground">{{ line.detail }}</span>
                                    </span>
                                    <span class="shrink-0 tabular-nums">{{ line.monthly_formatted }}</span>
                                </li>
                            </ul>
                            <Separator />
                            <div>
                                <p class="flex items-baseline justify-between gap-2">
                                    <span class="text-sm text-muted-foreground">Per month</span>
                                    <span>
                                        <span class="font-heading text-3xl font-semibold tabular-nums">{{
                                            quote.monthly_formatted
                                        }}</span>
                                        <span class="ml-1 text-sm text-muted-foreground">credits</span>
                                    </span>
                                </p>
                                <p class="mt-1 text-right text-xs text-muted-foreground">
                                    <span class="tabular-nums">{{ quote.hourly_formatted }}</span> credits per hour
                                </p>
                            </div>
                            <p v-if="quote.setup_fee > 0" class="flex justify-between text-sm">
                                <span class="text-muted-foreground">One-time setup fee</span>
                                <span class="tabular-nums">{{ quote.setup_fee_formatted }}</span>
                            </p>
                            <Separator />
                            <dl class="grid grid-cols-2 gap-x-4 gap-y-1.5 text-sm">
                                <template v-for="resource in resources" :key="resource.label">
                                    <dt class="text-muted-foreground">{{ resource.label }}</dt>
                                    <dd class="text-right font-medium tabular-nums">{{ resource.value }}</dd>
                                </template>
                            </dl>
                        </template>

                        <Button v-if="orderable" size="lg" as-child class="w-full">
                            <Link :href="checkoutHref">Continue to checkout <ArrowRight /></Link>
                        </Button>
                        <Button v-else size="lg" class="w-full" disabled>
                            <PackageX /> {{ product.in_stock ? 'Not available' : 'Out of stock' }}
                        </Button>
                    </CardContent>
                </Card>
            </aside>
        </div>
    </div>

    <div
        v-if="quote"
        class="fixed inset-x-0 bottom-0 z-30 border-t bg-background/90 px-4 py-3 backdrop-blur-lg lg:hidden"
    >
        <div class="mx-auto flex max-w-7xl items-center justify-between gap-4">
            <p class="min-w-0">
                <span class="font-heading text-xl font-semibold tabular-nums">{{ quote.monthly_formatted }}</span>
                <span class="ml-1 text-sm text-muted-foreground">credits / mo</span>
                <span class="block text-xs text-muted-foreground">
                    {{ quote.hourly_formatted }} / hour, billed hourly
                </span>
            </p>
            <Button v-if="orderable" as-child>
                <Link :href="checkoutHref">Checkout <ArrowRight /></Link>
            </Button>
            <Button v-else disabled>{{ product.in_stock ? 'Not available' : 'Out of stock' }}</Button>
        </div>
    </div>
</template>
