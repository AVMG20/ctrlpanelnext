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
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import { describeAddon } from '@/lib/resources';
import { checkoutUrl, selectionQuery } from '@/lib/selection';
import { cn } from '@/lib/utils';
import type {
    AddonDisplay,
    AddonResource,
    Credits,
    DraftPreview,
    OptionKind,
    ProductCard,
    QuoteSummary,
    Selection,
} from '@/types';

defineOptions({ layout: StoreLayout });

interface OptionValue {
    id: number;
    label: string;
    price_per_month: Credits;
    price_per_month_formatted: string;
    is_default: boolean;
}

/** An option the product offers, with the choices it sells. One is always chosen. */
interface ProductOption {
    id: number;
    name: string;
    description: string | null;
    type: OptionKind;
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
    draft_preview?: DraftPreview | null;
}>();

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
    chosen.options[option.id] = Number(value);

    requote();
}

function chosenValue(option: ProductOption): string | undefined {
    const value = chosen.options[option.id];

    return value === undefined ? undefined : String(value);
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

/** Splits "25 GB" into the figure and its unit, so the figure can be set large. */
function figure(value: string): { number: string; unit: string } {
    const match = /^([\d.,]+)\s*(.*)$/.exec(value);

    return match ? { number: match[1], unit: match[2] } : { number: value, unit: '' };
}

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

const orderable = computed(
    () => props.product.in_stock && !props.is_preview && !props.draft_preview && props.quote !== null,
);
const checkoutHref = computed(() => checkoutUrl(props.product.slug, chosen));
</script>

<template>
    <div class="shell pt-10 pb-28 lg:pb-0">
        <nav aria-label="Breadcrumb" class="text-sm font-bold text-secondary-foreground">
            <Link href="/" class="underline decoration-answer decoration-2 underline-offset-4 hover:text-foreground"
                >Store</Link
            >
            <span class="mx-2" aria-hidden="true">/</span>
            <Link
                :href="`/store/${category.slug}`"
                class="underline decoration-answer decoration-2 underline-offset-4 hover:text-foreground"
                >{{ category.name }}</Link
            >
            <span class="mx-2" aria-hidden="true">/</span>
            <span class="text-foreground" aria-current="page">{{ product.name }}</span>
        </nav>

        <Alert v-if="is_preview" class="mt-6 border-2 border-warning bg-card">
            <EyeOff class="text-warning" />
            <AlertDescription
                >This product isn’t listed. Only admins can see this preview, and it can’t be ordered.</AlertDescription
            >
        </Alert>

        <div class="mt-6 grid gap-8 lg:grid-cols-[minmax(0,1fr)_24rem] xl:gap-16">
            <div class="flex min-w-0 flex-col gap-12">
                <header
                    :class="
                        cn(
                            'relative isolate flex flex-col justify-end overflow-hidden rounded-lg border-2',
                            category.image_url ? 'min-h-80 p-6 sm:p-8' : 'bg-card p-6 sm:p-8',
                        )
                    "
                >
                    <template v-if="category.image_url">
                        <div
                            class="screen absolute inset-0 -z-1 before:absolute before:inset-0 before:z-1 before:bg-linear-to-t before:from-background before:via-background/80 before:to-background/5"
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
                    <div class="flex items-center gap-5">
                        <CategoryIcon
                            :icon="category.icon"
                            class="size-14 shrink-0 rounded-md border-2 border-foreground sm:size-16"
                        />
                        <div class="min-w-0">
                            <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
                                <h1 class="display-line text-display-s">{{ product.name }}</h1>
                                <Badge
                                    v-if="!product.in_stock"
                                    variant="outline"
                                    class="rounded-none border-2 font-bold"
                                    >Sold out</Badge
                                >
                                <Badge
                                    v-else-if="product.badge"
                                    class="rounded-none border-2 border-foreground font-bold"
                                    >{{ product.badge }}</Badge
                                >
                            </div>
                            <p v-if="product.short_description" class="mt-2 text-lead text-secondary-foreground">
                                {{ product.short_description }}
                            </p>
                        </div>
                    </div>
                </header>

                <section aria-labelledby="specs-title">
                    <h2 id="specs-title" class="sr-only">What’s included</h2>
                    <dl
                        class="grid grid-cols-2 gap-y-6 border-y-2 py-6 md:auto-cols-fr md:grid-flow-col [&>:last-child:nth-child(odd)]:col-span-2 md:[&>:last-child:nth-child(odd)]:col-span-1"
                    >
                        <div
                            v-for="spec in specs"
                            :key="spec.label"
                            class="flex min-w-0 flex-col-reverse gap-1 px-4 md:border-l-2 md:first:border-l-0 md:first:pl-0"
                        >
                            <dt class="text-sm text-muted-foreground">{{ spec.label }}</dt>
                            <dd class="flex flex-wrap items-baseline gap-x-1.5">
                                <span class="figure text-figure">{{ figure(spec.value).number }}</span>
                                <span v-if="figure(spec.value).unit" class="text-sm font-bold">{{
                                    figure(spec.value).unit
                                }}</span>
                            </dd>
                        </div>
                    </dl>
                </section>

                <section
                    v-if="product.options.length > 0"
                    aria-labelledby="configure-title"
                    class="rounded-lg border-2 bg-card p-6 sm:p-8"
                >
                    <h2 id="configure-title" class="text-title leading-tight font-black">Configure your server</h2>
                    <p class="mt-2 text-muted-foreground">Choose how your server is set up.</p>
                    <div class="mt-8 flex flex-col gap-10">
                        <template v-for="option in product.options" :key="option.id">
                            <div v-if="isToggle(option)" class="flex items-start justify-between gap-4">
                                <div class="min-w-0">
                                    <Label :for="`option-${option.id}`" class="text-base font-black">{{
                                        option.name
                                    }}</Label>
                                    <p v-if="option.description" class="mt-1 text-muted-foreground">
                                        {{ option.description }}
                                    </p>
                                </div>
                                <div class="flex shrink-0 items-center gap-3">
                                    <span
                                        v-if="option.values[1].price_per_month > 0"
                                        class="text-sm text-muted-foreground tabular-nums"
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
                                <legend class="text-base font-black">{{ option.name }}</legend>
                                <p v-if="option.description" class="-mt-1 text-muted-foreground">
                                    {{ option.description }}
                                </p>

                                <Select
                                    v-if="option.type === 'select'"
                                    :model-value="chosenValue(option)"
                                    @update:model-value="(value) => choose(option, String(value))"
                                >
                                    <SelectTrigger
                                        class="w-full rounded-lg border-2 border-muted-foreground text-base data-[size=default]:h-12 sm:w-96"
                                        :aria-label="option.name"
                                    >
                                        <SelectValue placeholder="Choose…" />
                                    </SelectTrigger>
                                    <SelectContent>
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
                                    class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3"
                                >
                                    <button
                                        v-for="value in option.values"
                                        :key="value.id"
                                        type="button"
                                        role="radio"
                                        :aria-checked="chosenValue(option) === String(value.id)"
                                        :class="
                                            cn(
                                                'flex min-h-12 items-center gap-3 rounded-lg border-2 px-4 py-2 text-left transition-colors duration-(--dur-micro) ease-out',
                                                chosenValue(option) === String(value.id)
                                                    ? 'border-primary bg-primary/10'
                                                    : 'hover:border-foreground',
                                            )
                                        "
                                        @click="choose(option, String(value.id))"
                                    >
                                        <span
                                            :class="
                                                cn(
                                                    'flex size-4 shrink-0 items-center justify-center rounded-sm border-2 border-current',
                                                    chosenValue(option) === String(value.id) &&
                                                        'border-primary bg-primary text-primary-foreground',
                                                )
                                            "
                                        >
                                            <Check v-if="chosenValue(option) === String(value.id)" class="size-3" />
                                        </span>
                                        <span class="min-w-0 flex-1 truncate font-bold">{{ value.label }}</span>
                                        <span class="shrink-0 text-sm whitespace-nowrap tabular-nums">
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
                    </div>
                </section>

                <section
                    v-if="product.addons.length > 0"
                    aria-labelledby="addons-title"
                    class="rounded-lg border-2 bg-card p-6 sm:p-8"
                >
                    <h2 id="addons-title" class="text-title leading-tight font-black">Add-ons</h2>
                    <p class="mt-2 text-muted-foreground">Extras billed hourly alongside your plan.</p>
                    <div class="mt-6 flex flex-col divide-y">
                        <div
                            v-for="addon in product.addons"
                            :key="addon.id"
                            class="flex flex-wrap items-center gap-4 py-5 first:pt-0 last:pb-0"
                        >
                            <div class="min-w-0 flex-1">
                                <p class="font-black">{{ addon.name }}</p>
                                <p class="text-muted-foreground">
                                    {{ addon.description ?? describeAddon(addon.resource, addon.amount) }}
                                </p>
                                <p class="mt-1 text-sm text-muted-foreground tabular-nums">
                                    {{ addon.price_per_month_formatted }} credits / month<template
                                        v-if="addon.display === 'quantity'"
                                        >&nbsp;each, up to {{ addon.max_quantity }}</template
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
                                class="flex items-center gap-2"
                                role="group"
                                :aria-label="`${addon.name} quantity`"
                            >
                                <Button
                                    variant="press-quiet"
                                    size="icon"
                                    class="size-11"
                                    :disabled="quantity(addon) === 0"
                                    :aria-label="`Remove one ${addon.name}`"
                                    @click="step(addon, -1)"
                                >
                                    <Minus />
                                </Button>
                                <output class="w-10 text-center text-lg font-black tabular-nums" aria-live="polite">
                                    {{ quantity(addon) }}
                                </output>
                                <Button
                                    variant="press-quiet"
                                    size="icon"
                                    class="size-11"
                                    :disabled="quantity(addon) >= addon.max_quantity"
                                    :aria-label="`Add one ${addon.name}`"
                                    @click="step(addon, 1)"
                                >
                                    <Plus />
                                </Button>
                            </div>
                        </div>
                    </div>
                </section>
            </div>

            <aside class="lg:sticky lg:top-24 lg:self-start" aria-labelledby="summary-title">
                <div class="rounded-lg border-2 border-t-8 border-t-primary bg-card p-6">
                    <h2
                        id="summary-title"
                        class="flex items-center justify-between text-title leading-tight font-black"
                    >
                        Order summary
                        <LoaderCircle v-if="loading" class="size-5 animate-spin text-muted-foreground" />
                    </h2>
                    <p class="mt-2 text-sm text-muted-foreground">
                        Billed hourly from your credit balance. Cancel anytime.
                    </p>
                    <div :class="cn('mt-6 flex flex-col gap-5 transition-opacity', loading && 'opacity-60')">
                        <Alert v-if="selection_error" variant="destructive" class="border-2 border-destructive">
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
                                        <span v-if="line.detail" class="font-bold text-foreground">{{
                                            line.detail
                                        }}</span>
                                    </span>
                                    <span class="shrink-0 font-bold tabular-nums">{{ line.monthly_formatted }}</span>
                                </li>
                            </ul>
                            <div class="border-y-2 py-5">
                                <p class="text-sm font-bold">Per month</p>
                                <p class="mt-1 flex items-baseline gap-2">
                                    <span class="figure text-display-s">{{ quote.monthly_formatted }}</span>
                                    <span class="font-bold">credits</span>
                                </p>
                                <p class="mt-2 text-sm text-muted-foreground">
                                    <span class="tabular-nums">{{ quote.hourly_formatted }}</span> credits per hour
                                </p>
                            </div>
                            <p v-if="quote.setup_fee > 0" class="flex justify-between text-sm">
                                <span class="text-muted-foreground">One-time setup fee</span>
                                <span class="font-bold tabular-nums">{{ quote.setup_fee_formatted }}</span>
                            </p>
                            <dl class="grid grid-cols-2 gap-x-4 gap-y-1.5 text-sm">
                                <template v-for="resource in resources" :key="resource.label">
                                    <dt class="text-muted-foreground">{{ resource.label }}</dt>
                                    <dd class="text-right font-bold tabular-nums">{{ resource.value }}</dd>
                                </template>
                            </dl>
                        </template>

                        <Button v-if="orderable" variant="press" size="xl" as-child class="w-full">
                            <Link :href="checkoutHref">Continue to checkout <ArrowRight /></Link>
                        </Button>
                        <Button v-else variant="press-quiet" size="xl" class="w-full" disabled>
                            <PackageX /> {{ product.in_stock ? 'Not available' : 'Out of stock' }}
                        </Button>
                    </div>
                </div>
            </aside>
        </div>
    </div>

    <div v-if="quote" class="fixed inset-x-0 bottom-0 z-30 border-t-2 bg-card py-3 lg:hidden">
        <div class="shell flex items-center justify-between gap-4">
            <p class="min-w-0">
                <span class="text-xl font-black tabular-nums">{{ quote.monthly_formatted }}</span>
                <span class="ml-1 text-sm font-bold">credits / mo</span>
                <span class="block text-sm text-muted-foreground"> {{ quote.hourly_formatted }} credits per hour </span>
            </p>
            <Button v-if="orderable" variant="press" size="lg" as-child>
                <Link :href="checkoutHref">Checkout <ArrowRight /></Link>
            </Button>
            <Button v-else variant="press-quiet" size="lg" disabled>{{
                product.in_stock ? 'Not available' : 'Out of stock'
            }}</Button>
        </div>
    </div>
</template>
