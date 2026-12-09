<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ExternalLink, LoaderCircle } from '@lucide/vue';
import { computed, ref, watch } from 'vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import RichTextEditor from '@/components/RichTextEditor.vue';
import ProductOptions from '@/components/admin/ProductOptions.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { describeAddon } from '@/lib/resources';
import { slugify } from '@/lib/slug';
import type { AddonResource, AdminProductOption, Limits, TemplateVariableChoice } from '@/types';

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
    content_before: string | null;
    content_after: string | null;
    price_per_month_formatted: string;
    setup_fee_formatted: string;
    addon_ids: number[];
    options: AdminProductOption[];
    servers_count: number;
    store_url: string;
}

interface Choices {
    categories: { id: number; name: string }[];
    game_templates: { id: number; name: string; variables: TemplateVariableChoice[] }[];
    addons: {
        id: number;
        name: string;
        resource: AddonResource;
        amount: number;
        price_per_month_formatted: string;
        is_active: boolean;
    }[];
}

const props = defineProps<{ product: Product | null; choices: Choices }>();

const product = props.product;

const form = useForm({
    category_id: product?.category_id ?? props.choices.categories[0]?.id ?? null,
    game_template_id: product?.game_template_id ?? props.choices.game_templates[0]?.id ?? null,
    name: product?.name ?? '',
    slug: product?.slug ?? '',
    short_description: product?.short_description ?? '',
    badge: product?.badge ?? '',
    is_visible: product?.is_visible ?? true,
    is_featured: product?.is_featured ?? false,
    stock: (product?.stock ?? '') as number | string,
    sort_order: product?.sort_order ?? 0,
    memory_mb: product?.memory_mb ?? 2048,
    cpu_percent: product?.cpu_percent ?? 100,
    disk_mb: product?.disk_mb ?? 10240,
    swap_mb: product?.swap_mb ?? 0,
    port_limit: product?.port_limit ?? 1,
    backup_limit: product?.backup_limit ?? 1,
    database_limit: (product?.database_limit ?? '') as number | string,
    price_per_month: product?.price_per_month_formatted ?? '',
    setup_fee: product?.setup_fee_formatted ?? '0',
    content_before: product?.content_before ?? null,
    content_after: product?.content_after ?? null,
    addon_ids: product?.addon_ids ?? ([] as number[]),
});

const slugEdited = ref(product !== null);
watch(
    () => form.name,
    (name) => {
        if (!slugEdited.value) {
            form.slug = slugify(name);
        }
    },
);

const variables = computed(
    () => props.choices.game_templates.find((template) => template.id === product?.game_template_id)?.variables ?? [],
);

const resources = [
    { key: 'memory_mb', label: 'Memory', unit: 'MB' },
    { key: 'cpu_percent', label: 'CPU', unit: '%', hint: '100% is one core' },
    { key: 'disk_mb', label: 'Disk', unit: 'MB' },
    { key: 'swap_mb', label: 'Swap', unit: 'MB' },
    { key: 'port_limit', label: 'Ports', unit: '' },
    { key: 'backup_limit', label: 'Backup slots', unit: '' },
] as const;

function toggleAddon(id: number, checked: boolean) {
    form.addon_ids = checked ? [...form.addon_ids, id] : form.addon_ids.filter((candidate) => candidate !== id);
}

function optionalNumber(value: number | string): number | null {
    return value === '' || value === null ? null : Number(value);
}

function submit() {
    form.transform((data) => ({
        ...data,
        stock: optionalNumber(data.stock),
        database_limit: optionalNumber(data.database_limit),
    }));

    if (product) {
        form.put(`/admin/products/${product.id}`, { preserveScroll: true });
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
            <Button variant="outline" as-child>
                <Link :href="product.store_url"><ExternalLink /> Preview</Link>
            </Button>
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
                        <div class="grid gap-2">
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
                        <div class="grid gap-2">
                            <Label for="game_template_id">Game template</Label>
                            <Select
                                :model-value="
                                    form.game_template_id === null ? undefined : String(form.game_template_id)
                                "
                                @update:model-value="(value) => (form.game_template_id = Number(value))"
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
                        <div class="grid gap-2">
                            <Label for="name">Name</Label>
                            <Input id="name" v-model="form.name" required :aria-invalid="!!form.errors.name" />
                            <InputError :message="form.errors.name" />
                        </div>
                        <div class="grid gap-2">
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
                        <div class="grid gap-2">
                            <Label for="badge">Badge</Label>
                            <Input id="badge" v-model="form.badge" maxlength="32" placeholder="Popular" />
                            <InputError :message="form.errors.badge" />
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Resources</CardTitle>
                        <CardDescription>What every server of this plan gets. Addons can raise them.</CardDescription>
                    </CardHeader>
                    <CardContent class="grid gap-4 sm:grid-cols-3">
                        <div v-for="resource in resources" :key="resource.key" class="grid gap-2">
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
                        <div class="grid gap-2">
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
                        <div class="grid gap-2">
                            <Label for="price_per_month">Credits per month</Label>
                            <Input
                                id="price_per_month"
                                v-model="form.price_per_month"
                                inputmode="decimal"
                                required
                                placeholder="4.000"
                                :aria-invalid="!!form.errors.price_per_month"
                            />
                            <InputError :message="form.errors.price_per_month" />
                        </div>
                        <div class="grid gap-2">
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
                        <CardTitle>Order page content</CardTitle>
                        <CardDescription>Shown above and below the configurator.</CardDescription>
                    </CardHeader>
                    <CardContent class="flex flex-col gap-5">
                        <div class="grid gap-2">
                            <Label for="content_before">Before the configurator</Label>
                            <RichTextEditor id="content_before" v-model="form.content_before" />
                            <InputError :message="form.errors.content_before" />
                        </div>
                        <div class="grid gap-2">
                            <Label for="content_after">After the configurator</Label>
                            <RichTextEditor id="content_after" v-model="form.content_after" />
                            <InputError :message="form.errors.content_after" />
                        </div>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Addons</CardTitle>
                        <CardDescription>Upsells customers may add to this plan.</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <p v-if="choices.addons.length === 0" class="text-sm text-muted-foreground">
                            No addons yet.
                            <Link href="/admin/addons/create" class="text-primary hover:underline">Create one</Link>.
                        </p>
                        <div v-else class="grid gap-2 sm:grid-cols-2">
                            <Label
                                v-for="addon in choices.addons"
                                :key="addon.id"
                                class="flex cursor-pointer items-start gap-3 rounded-lg border p-3 font-normal has-[[data-state=checked]]:border-primary/60 has-[[data-state=checked]]:bg-primary/5"
                            >
                                <Checkbox
                                    :model-value="form.addon_ids.includes(addon.id)"
                                    class="mt-0.5"
                                    @update:model-value="(checked) => toggleAddon(addon.id, checked === true)"
                                />
                                <span class="min-w-0">
                                    <span class="flex items-center gap-2 font-medium">
                                        {{ addon.name }}
                                        <Badge v-if="!addon.is_active" variant="outline">Inactive</Badge>
                                    </span>
                                    <span class="text-xs text-muted-foreground">
                                        {{ describeAddon(addon.resource, addon.amount) }} ·
                                        {{ addon.price_per_month_formatted }} / mo
                                    </span>
                                </span>
                            </Label>
                        </div>
                        <InputError :message="form.errors.addon_ids" />
                    </CardContent>
                </Card>
            </form>

            <ProductOptions v-if="product" :product-id="product.id" :options="product.options" :variables="variables" />
            <Card v-else>
                <CardHeader>
                    <CardTitle>Configuration options</CardTitle>
                    <CardDescription
                        >Save the product first, then add options such as the server software.</CardDescription
                    >
                </CardHeader>
            </Card>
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
                    <div class="grid gap-2">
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
                    <div class="grid gap-2">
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
            </div>
        </div>
    </div>
</template>
