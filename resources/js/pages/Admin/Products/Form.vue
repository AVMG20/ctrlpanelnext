<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ExternalLink, LoaderCircle } from '@lucide/vue';
import { computed, ref, watch } from 'vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import DraftStatus from '@/components/admin/DraftStatus.vue';
import ProductOptions from '@/components/admin/ProductOptions.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { useDraft } from '@/lib/drafts';
import { describeAddon } from '@/lib/resources';
import { slugify } from '@/lib/slug';
import type { AddonDisplay, AddonResource, Limits, OptionTerms, TemplateOrderOption } from '@/types';

defineOptions({ layout: AdminLayout });

interface Product extends Limits {
    id: number;
    category_id: number;
    game_template_id: number;
    name: string;
    slug: string;
    short_description: string | null;
    badge: string | null;
    is_visible: boolean;
    is_featured: boolean;
    stock: number | null;
    sort_order: number;
    price_per_month_formatted: string;
    setup_fee_formatted: string;
    addons: AddonTerms[];
    options: OptionTerms[];
    servers_count: number;
}

/** How the product offers an addon. Empty fields fall back to the addon's own maximum and price. */
interface AddonTerms {
    addon_id: number;
    display: AddonDisplay;
    max_quantity: number | null;
    price_per_month: string | null;
}

interface Choices {
    categories: { id: number; name: string }[];
    game_templates: { id: number; name: string; order_options: TemplateOrderOption[] }[];
    addons: {
        id: number;
        name: string;
        resource: AddonResource;
        amount: number;
        price_per_month_formatted: string;
        max_quantity: number;
        default_display: AddonDisplay;
        is_active: boolean;
    }[];
}

/** The form as the admin left it, autosaved but not yet published. Numbers may be half-typed. */
interface ProductDraft {
    category_id: number | null;
    game_template_id: number | null;
    name: string | null;
    slug: string | null;
    short_description: string | null;
    badge: string | null;
    is_visible: boolean;
    is_featured: boolean;
    stock: number | null;
    sort_order: number | null;
    memory_mb: number | null;
    cpu_percent: number | null;
    disk_mb: number | null;
    swap_mb: number | null;
    port_limit: number | null;
    backup_limit: number | null;
    database_limit: number | null;
    price_per_month: string | null;
    setup_fee: string | null;
    addons: AddonTerms[];
    options?: OptionTerms[];
}

const props = defineProps<{
    product: Product | null;
    choices: Choices;
    draft?: ProductDraft | null;
    draft_saved_at?: string | null;
}>();

const product = props.product;

const source: ProductDraft = props.draft ?? {
    category_id: product?.category_id ?? props.choices.categories[0]?.id ?? null,
    game_template_id: product?.game_template_id ?? props.choices.game_templates[0]?.id ?? null,
    name: product?.name ?? '',
    slug: product?.slug ?? '',
    short_description: product?.short_description ?? '',
    badge: product?.badge ?? '',
    is_visible: product?.is_visible ?? true,
    is_featured: product?.is_featured ?? false,
    stock: product?.stock ?? null,
    sort_order: product?.sort_order ?? 0,
    memory_mb: product?.memory_mb ?? 2048,
    cpu_percent: product?.cpu_percent ?? 100,
    disk_mb: product?.disk_mb ?? 10240,
    swap_mb: product?.swap_mb ?? 0,
    port_limit: product?.port_limit ?? 1,
    backup_limit: product?.backup_limit ?? 1,
    database_limit: product?.database_limit ?? null,
    price_per_month: product?.price_per_month_formatted ?? '',
    setup_fee: product?.setup_fee_formatted ?? '0',
    addons: product?.addons ?? [],
    options: product?.options ?? [],
};

const form = useForm({
    category_id: source.category_id,
    game_template_id: source.game_template_id,
    name: source.name ?? '',
    slug: source.slug ?? '',
    short_description: source.short_description ?? '',
    badge: source.badge ?? '',
    is_visible: source.is_visible,
    is_featured: source.is_featured,
    stock: (source.stock ?? '') as number | string,
    sort_order: (source.sort_order ?? '') as number | string,
    memory_mb: (source.memory_mb ?? '') as number | string,
    cpu_percent: (source.cpu_percent ?? '') as number | string,
    disk_mb: (source.disk_mb ?? '') as number | string,
    swap_mb: (source.swap_mb ?? '') as number | string,
    port_limit: (source.port_limit ?? '') as number | string,
    backup_limit: (source.backup_limit ?? '') as number | string,
    database_limit: (source.database_limit ?? '') as number | string,
    price_per_month: source.price_per_month ?? '',
    setup_fee: source.setup_fee ?? '',
    addons: source.addons.map((terms) => ({
        ...terms,
        max_quantity: (terms.max_quantity ?? '') as number | string,
        price_per_month: terms.price_per_month ?? '',
    })),
    options: optionTerms(source.game_template_id, source.options ?? []),
});

const draft = product
    ? useDraft({ url: `/admin/products/${product.id}/draft`, payload, savedAt: props.draft_saved_at ?? null })
    : null;

const slugEdited = ref(product !== null);
watch(
    () => form.name,
    (name) => {
        if (!slugEdited.value) {
            form.slug = slugify(name);
        }
    },
);

const template = computed(() => props.choices.game_templates.find((choice) => choice.id === form.game_template_id));

/**
 * The template's order options with the product's terms: what it saved, else the defaults (a
 * required option is offered, every choice sold without a surcharge, the template's default).
 */
function optionTerms(templateId: number | null, saved: OptionTerms[]): OptionTerms[] {
    const options = props.choices.game_templates.find((choice) => choice.id === templateId)?.order_options ?? [];

    return options.map((option) => {
        const terms = saved.find((entry) => entry.env_key === option.key);

        return {
            env_key: option.key,
            is_offered: option.required || (terms?.is_offered ?? false),
            default: terms?.default ?? option.default,
            choices: option.choices.map((choice) => {
                const sold = terms?.choices.find((entry) => entry.value === choice.value);
                const price = sold?.price_per_month ?? '';

                return {
                    value: choice.value,
                    is_offered: sold?.is_offered ?? true,
                    price_per_month: price === '0' ? '' : price,
                };
            }),
        };
    });
}

const pendingTemplate = ref<number | null>(null);

/** A new template brings its own options, so changing a saved product's template asks first. */
function chooseTemplate(id: number) {
    if (id === form.game_template_id) {
        return;
    }

    if (product && form.options.length > 0) {
        pendingTemplate.value = id;
    } else {
        applyTemplate(id);
    }
}

function applyTemplate(id: number) {
    form.game_template_id = id;
    form.options = optionTerms(id, []);
    pendingTemplate.value = null;
}

const resources = [
    { key: 'memory_mb', label: 'Memory', unit: 'MB' },
    { key: 'cpu_percent', label: 'CPU', unit: '%', hint: '100% is one core' },
    { key: 'disk_mb', label: 'Disk', unit: 'MB' },
    { key: 'swap_mb', label: 'Swap', unit: 'MB' },
    { key: 'port_limit', label: 'Ports', unit: '' },
    { key: 'backup_limit', label: 'Backup slots', unit: '' },
] as const;

function addonIndex(id: number): number {
    return form.addons.findIndex((terms) => terms.addon_id === id);
}

function offerAddon(addon: Choices['addons'][number], offered: boolean) {
    form.addons = offered
        ? [
              ...form.addons,
              { addon_id: addon.id, display: addon.default_display, max_quantity: '', price_per_month: '' },
          ]
        : form.addons.filter((terms) => terms.addon_id !== addon.id);
}

function addonError(id: number, field: keyof AddonTerms): string | undefined {
    return (form.errors as Record<string, string | undefined>)[`addons.${addonIndex(id)}.${field}`];
}

function optionalNumber(value: number | string): number | null {
    return value === '' || value === null ? null : Number(value);
}

/** The form's fields as the server reads them: empty numbers become `null`. */
function payload() {
    const data = form.data();

    return {
        ...data,
        stock: optionalNumber(data.stock),
        sort_order: optionalNumber(data.sort_order),
        memory_mb: optionalNumber(data.memory_mb),
        cpu_percent: optionalNumber(data.cpu_percent),
        disk_mb: optionalNumber(data.disk_mb),
        swap_mb: optionalNumber(data.swap_mb),
        port_limit: optionalNumber(data.port_limit),
        backup_limit: optionalNumber(data.backup_limit),
        database_limit: optionalNumber(data.database_limit),
        price_per_month: data.price_per_month === '' ? null : data.price_per_month,
        setup_fee: data.setup_fee === '' ? null : data.setup_fee,
        addons: data.addons.map((terms) => ({
            ...terms,
            max_quantity: terms.display === 'toggle' ? null : optionalNumber(terms.max_quantity),
            price_per_month: terms.price_per_month === '' ? null : terms.price_per_month,
        })),
        options: data.options.map((terms) => ({
            ...terms,
            choices: terms.choices.map((choice) => ({
                ...choice,
                price_per_month: choice.price_per_month?.trim() ? choice.price_per_month.trim() : null,
            })),
        })),
    };
}

function submit() {
    form.transform(payload);

    if (product) {
        draft?.pause();
        form.put(`/admin/products/${product.id}`, {
            preserveScroll: true,
            onSuccess: () => draft?.published(),
            onError: () => draft?.resume(),
        });
    } else {
        form.post('/admin/products', { preserveScroll: true });
    }
}
</script>

<template>
    <PageHeader
        :title="product ? `Edit ${product.name}` : 'New product'"
        description="A plan customers can order: its resources, price, and order page."
    >
        <template v-if="product" #actions>
            <Badge v-if="product.servers_count > 0" variant="outline">
                {{ product.servers_count }} {{ product.servers_count === 1 ? 'server' : 'servers' }}
            </Badge>
            <Button v-if="draft" variant="outline" @click="draft.openPreview()"><ExternalLink /> Preview</Button>
        </template>
    </PageHeader>

    <div class="grid gap-6 lg:grid-cols-[1fr_20rem]">
        <div class="flex min-w-0 flex-col gap-6">
            <form id="product-form" class="flex flex-col gap-6" @submit.prevent="submit">
                <Card>
                    <CardHeader>
                        <CardTitle>Details</CardTitle>
                        <CardDescription
                            >Where the product is listed and what customers see on its card.</CardDescription
                        >
                    </CardHeader>
                    <CardContent class="grid gap-4 sm:grid-cols-2">
                        <div class="grid content-start gap-2">
                            <Label for="category_id">Category</Label>
                            <Select
                                :model-value="form.category_id === null ? undefined : String(form.category_id)"
                                @update:model-value="(value) => (form.category_id = Number(value))"
                            >
                                <SelectTrigger id="category_id" class="w-full"
                                    ><SelectValue placeholder="Choose…"
                                /></SelectTrigger>
                                <SelectContent>
                                    <SelectItem
                                        v-for="category in choices.categories"
                                        :key="category.id"
                                        :value="String(category.id)"
                                    >
                                        {{ category.name }}
                                    </SelectItem>
                                </SelectContent>
                            </Select>
                            <InputError :message="form.errors.category_id" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="game_template_id">Game template</Label>
                            <Select
                                :model-value="
                                    form.game_template_id === null ? undefined : String(form.game_template_id)
                                "
                                @update:model-value="(value) => chooseTemplate(Number(value))"
                            >
                                <SelectTrigger id="game_template_id" class="w-full">
                                    <SelectValue placeholder="Choose…" />
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectItem
                                        v-for="template in choices.game_templates"
                                        :key="template.id"
                                        :value="String(template.id)"
                                    >
                                        {{ template.name }}
                                    </SelectItem>
                                </SelectContent>
                            </Select>
                            <InputError :message="form.errors.game_template_id" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="name">Name</Label>
                            <Input id="name" v-model="form.name" required :aria-invalid="!!form.errors.name" />
                            <InputError :message="form.errors.name" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="slug">Slug</Label>
                            <Input
                                id="slug"
                                v-model="form.slug"
                                required
                                :aria-invalid="!!form.errors.slug"
                                @input="slugEdited = true"
                            />
                            <InputError :message="form.errors.slug" />
                        </div>
                        <div class="grid gap-2 sm:col-span-2">
                            <Label for="short_description">Short description</Label>
                            <Input id="short_description" v-model="form.short_description" maxlength="500" />
                            <InputError :message="form.errors.short_description" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="badge">Badge</Label>
                            <Input id="badge" v-model="form.badge" maxlength="32" placeholder="Popular" />
                            <InputError :message="form.errors.badge" />
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Resources</CardTitle>
                        <CardDescription>What every server of this plan gets.</CardDescription>
                    </CardHeader>
                    <CardContent class="grid gap-4 sm:grid-cols-3">
                        <div v-for="resource in resources" :key="resource.key" class="grid content-start gap-2">
                            <Label :for="resource.key">
                                {{ resource.label }}
                                <span v-if="resource.unit" class="text-muted-foreground">({{ resource.unit }})</span>
                            </Label>
                            <Input
                                :id="resource.key"
                                v-model.number="form[resource.key]"
                                type="number"
                                min="0"
                                required
                                :aria-invalid="!!form.errors[resource.key]"
                            />
                            <p v-if="'hint' in resource" class="text-xs text-muted-foreground">{{ resource.hint }}</p>
                            <InputError :message="form.errors[resource.key]" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="database_limit">Databases</Label>
                            <Input
                                id="database_limit"
                                v-model="form.database_limit"
                                type="number"
                                min="0"
                                placeholder="Unlimited"
                            />
                            <InputError :message="form.errors.database_limit" />
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Pricing</CardTitle>
                        <CardDescription>
                            In credits, with up to three decimals. Servers are billed hourly from the monthly price (730
                            hours a month).
                        </CardDescription>
                    </CardHeader>
                    <CardContent class="grid gap-4 sm:grid-cols-2">
                        <div class="grid content-start gap-2">
                            <Label for="price_per_month">Credits per month</Label>
                            <Input
                                id="price_per_month"
                                v-model="form.price_per_month"
                                inputmode="decimal"
                                required
                                placeholder="4"
                                :aria-invalid="!!form.errors.price_per_month"
                            />
                            <InputError :message="form.errors.price_per_month" />
                        </div>
                        <div class="grid content-start gap-2">
                            <Label for="setup_fee">One-time setup fee</Label>
                            <Input
                                id="setup_fee"
                                v-model="form.setup_fee"
                                inputmode="decimal"
                                required
                                :aria-invalid="!!form.errors.setup_fee"
                            />
                            <InputError :message="form.errors.setup_fee" />
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Addons</CardTitle>
                        <CardDescription>
                            Upsells customers may add to this plan, shown as a switch (one unit) or a quantity stepper.
                            Leave the maximum or price empty to use the addon's own.
                        </CardDescription>
                    </CardHeader>
                    <CardContent>
                        <p v-if="choices.addons.length === 0" class="text-sm text-muted-foreground">
                            No addons yet.
                            <Link href="/admin/addons/create" class="text-primary hover:underline">Create one</Link>.
                        </p>
                        <ul v-else class="divide-y rounded-lg border">
                            <li v-for="addon in choices.addons" :key="addon.id" class="flex flex-col gap-3 p-3">
                                <Label class="flex cursor-pointer items-start gap-3 font-normal">
                                    <Checkbox
                                        :model-value="addonIndex(addon.id) !== -1"
                                        class="mt-0.5"
                                        @update:model-value="(checked) => offerAddon(addon, checked === true)"
                                    />
                                    <span class="min-w-0">
                                        <span class="flex items-center gap-2 font-medium">
                                            {{ addon.name }}
                                            <Badge v-if="!addon.is_active" variant="outline">Inactive</Badge>
                                        </span>
                                        <span class="text-xs text-muted-foreground">
                                            {{ describeAddon(addon.resource, addon.amount) }} ·
                                            {{ addon.price_per_month_formatted }} / mo · up to
                                            {{ addon.max_quantity }}
                                        </span>
                                    </span>
                                </Label>
                                <div v-if="addonIndex(addon.id) !== -1" class="grid gap-3 pl-7 sm:grid-cols-3">
                                    <div class="grid content-start gap-1.5">
                                        <Label :for="`addon-${addon.id}-display`" class="text-xs">Shown as</Label>
                                        <Select v-model="form.addons[addonIndex(addon.id)].display">
                                            <SelectTrigger :id="`addon-${addon.id}-display`" size="sm" class="w-full">
                                                <SelectValue />
                                            </SelectTrigger>
                                            <SelectContent>
                                                <SelectItem value="toggle">Switch</SelectItem>
                                                <SelectItem value="quantity">Quantity</SelectItem>
                                            </SelectContent>
                                        </Select>
                                    </div>
                                    <div
                                        v-if="form.addons[addonIndex(addon.id)].display === 'quantity'"
                                        class="grid content-start gap-1.5"
                                    >
                                        <Label :for="`addon-${addon.id}-max`" class="text-xs">Maximum</Label>
                                        <Input
                                            :id="`addon-${addon.id}-max`"
                                            v-model="form.addons[addonIndex(addon.id)].max_quantity"
                                            type="number"
                                            min="1"
                                            class="h-8"
                                            :placeholder="String(addon.max_quantity)"
                                        />
                                        <InputError :message="addonError(addon.id, 'max_quantity')" />
                                    </div>
                                    <div class="grid content-start gap-1.5">
                                        <Label :for="`addon-${addon.id}-price`" class="text-xs"
                                            >Credits / month each</Label
                                        >
                                        <Input
                                            :id="`addon-${addon.id}-price`"
                                            v-model="form.addons[addonIndex(addon.id)].price_per_month"
                                            inputmode="decimal"
                                            class="h-8"
                                            :placeholder="addon.price_per_month_formatted"
                                        />
                                        <InputError :message="addonError(addon.id, 'price_per_month')" />
                                    </div>
                                </div>
                            </li>
                        </ul>
                        <InputError :message="form.errors.addons" />
                    </CardContent>
                </Card>
                <ProductOptions
                    v-model:terms="form.options"
                    :template-name="template?.name ?? null"
                    :options="template?.order_options ?? []"
                    :errors="form.errors"
                />
            </form>
        </div>

        <div class="flex flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>Availability</CardTitle>
                </CardHeader>
                <CardContent class="flex flex-col gap-4">
                    <Label class="flex items-center justify-between gap-4 font-normal">
                        <span>
                            <span class="block font-medium">Visible</span>
                            <span class="text-xs text-muted-foreground">Listed and orderable on the storefront.</span>
                        </span>
                        <Switch v-model="form.is_visible" />
                    </Label>
                    <Label class="flex items-center justify-between gap-4 font-normal">
                        <span>
                            <span class="block font-medium">Featured</span>
                            <span class="text-xs text-muted-foreground">Shown on the store's home page.</span>
                        </span>
                        <Switch v-model="form.is_featured" />
                    </Label>
                    <div class="grid content-start gap-2">
                        <Label for="stock">Stock</Label>
                        <Input
                            id="stock"
                            v-model="form.stock"
                            type="number"
                            min="0"
                            placeholder="Unlimited"
                            form="product-form"
                        />
                        <p class="text-xs text-muted-foreground">Leave empty to sell without a limit.</p>
                        <InputError :message="form.errors.stock" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="sort_order">Sort order</Label>
                        <Input
                            id="sort_order"
                            v-model.number="form.sort_order"
                            type="number"
                            min="0"
                            form="product-form"
                        />
                        <InputError :message="form.errors.sort_order" />
                    </div>
                </CardContent>
            </Card>

            <div class="flex flex-col gap-2 lg:sticky lg:top-20">
                <Button type="submit" form="product-form" :disabled="form.processing">
                    <LoaderCircle v-if="form.processing" class="animate-spin" />
                    {{ product ? 'Save changes' : 'Create product' }}
                </Button>
                <Button variant="ghost" as-child><Link href="/admin/products">Back to products</Link></Button>
                <DraftStatus
                    v-if="draft"
                    class="mt-1"
                    :status="draft.status.value"
                    :saved-at="draft.savedAt.value"
                    :error="draft.error.value"
                    :has-draft="draft.hasDraft.value"
                    @discard="draft.discard()"
                />
            </div>
        </div>
    </div>

    <Dialog
        :open="pendingTemplate !== null"
        @update:open="
            (open) => {
                if (!open) pendingTemplate = null;
            }
        "
    >
        <DialogContent class="sm:max-w-md">
            <DialogHeader>
                <DialogTitle>Change the game template?</DialogTitle>
                <DialogDescription>
                    The configuration options switch to the new template's, and the choices and surcharges set for this
                    plan are cleared. Nothing changes until you save, and existing servers keep their setup.
                </DialogDescription>
            </DialogHeader>
            <DialogFooter>
                <Button variant="outline" @click="pendingTemplate = null">Cancel</Button>
                <Button @click="pendingTemplate !== null && applyTemplate(pendingTemplate)">Change template</Button>
            </DialogFooter>
        </DialogContent>
    </Dialog>
</template>
