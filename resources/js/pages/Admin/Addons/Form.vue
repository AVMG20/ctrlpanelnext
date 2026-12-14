<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';
import { computed, ref, watch } from 'vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { addonResources, describeAddon } from '@/lib/resources';
import { slugify } from '@/lib/slug';
import type { AddonResource } from '@/types';

defineOptions({ layout: AdminLayout });

interface Addon {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    resource: AddonResource;
    amount: number;
    price_per_month_formatted: string;
    max_quantity: number;
    is_active: boolean;
    sort_order: number;
    product_ids: number[];
}

const props = defineProps<{ addon: Addon | null; products: { id: number; name: string; category: string }[] }>();

const form = useForm({
    name: props.addon?.name ?? '',
    slug: props.addon?.slug ?? '',
    description: props.addon?.description ?? '',
    resource: props.addon?.resource ?? ('backups' as AddonResource),
    amount: props.addon?.amount ?? 1,
    price_per_month: props.addon?.price_per_month_formatted ?? '',
    max_quantity: props.addon?.max_quantity ?? 1,
    is_active: props.addon?.is_active ?? true,
    sort_order: props.addon?.sort_order ?? 0,
    product_ids: props.addon?.product_ids ?? ([] as number[]),
});

const slugEdited = ref(props.addon !== null);
watch(
    () => form.name,
    (name) => {
        if (!slugEdited.value) {
            form.slug = slugify(name);
        }
    },
);

const unit = computed(() => addonResources.find((resource) => resource.value === form.resource)?.unit ?? '');
const preview = computed(() => describeAddon(form.resource, Number(form.amount) || 0));

const groups = computed(() => {
    const byCategory = new Map<string, { id: number; name: string }[]>();

    for (const product of props.products) {
        byCategory.set(product.category, [...(byCategory.get(product.category) ?? []), product]);
    }

    return [...byCategory.entries()];
});

function toggleProduct(id: number, checked: boolean) {
    form.product_ids = checked ? [...form.product_ids, id] : form.product_ids.filter((candidate) => candidate !== id);
}

function submit() {
    if (props.addon) {
        form.put(`/admin/addons/${props.addon.id}`, { preserveScroll: true });
    } else {
        form.post('/admin/addons', { preserveScroll: true });
    }
}
</script>

<template>
    <PageHeader
        :title="addon ? `Edit ${addon.name}` : 'New addon'"
        description="Customers buy addons per unit, on top of a plan's own resources."
    />

    <form class="grid gap-6 lg:grid-cols-[1fr_20rem]" @submit.prevent="submit">
        <div class="flex min-w-0 flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>Details</CardTitle>
                </CardHeader>
                <CardContent class="grid gap-4 sm:grid-cols-2">
                    <div class="grid content-start gap-2">
                        <Label for="name">Name</Label>
                        <Input id="name" v-model="form.name" required placeholder="Extra backup slot" />
                        <InputError :message="form.errors.name" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="slug">Slug</Label>
                        <Input id="slug" v-model="form.slug" required @input="slugEdited = true" />
                        <InputError :message="form.errors.slug" />
                    </div>
                    <div class="grid gap-2 sm:col-span-2">
                        <Label for="description">Description</Label>
                        <Textarea id="description" v-model="form.description" rows="2" />
                        <InputError :message="form.errors.description" />
                    </div>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>What one unit adds</CardTitle>
                    <CardDescription
                        >Each unit raises a server limit and costs the monthly price below.</CardDescription
                    >
                </CardHeader>
                <CardContent class="grid gap-4 sm:grid-cols-2">
                    <div class="grid content-start gap-2">
                        <Label for="resource">Resource</Label>
                        <Select v-model="form.resource">
                            <SelectTrigger id="resource" class="w-full"><SelectValue /></SelectTrigger>
                            <SelectContent>
                                <SelectItem
                                    v-for="resource in addonResources"
                                    :key="resource.value"
                                    :value="resource.value"
                                >
                                    {{ resource.label }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                        <InputError :message="form.errors.resource" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="amount"
                            >Amount per unit <span class="text-muted-foreground">({{ unit }})</span></Label
                        >
                        <Input id="amount" v-model.number="form.amount" type="number" min="1" required />
                        <p class="text-xs text-muted-foreground">{{ preview }} per unit</p>
                        <InputError :message="form.errors.amount" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="price_per_month">Credits per month, per unit</Label>
                        <Input id="price_per_month" v-model="form.price_per_month" inputmode="decimal" required />
                        <InputError :message="form.errors.price_per_month" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="max_quantity">Maximum per server</Label>
                        <Input id="max_quantity" v-model.number="form.max_quantity" type="number" min="1" required />
                        <InputError :message="form.errors.max_quantity" />
                    </div>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Offered on</CardTitle>
                    <CardDescription>The products customers may add this addon to.</CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-5">
                    <p v-if="products.length === 0" class="text-sm text-muted-foreground">No products yet.</p>
                    <div v-for="[category, items] in groups" :key="category" class="grid content-start gap-2">
                        <p class="text-xs font-medium tracking-wide text-muted-foreground uppercase">{{ category }}</p>
                        <div class="grid gap-2 sm:grid-cols-2">
                            <Label
                                v-for="product in items"
                                :key="product.id"
                                class="flex cursor-pointer items-center gap-3 rounded-md border px-3 py-2 font-normal has-[[data-state=checked]]:border-primary/60 has-[[data-state=checked]]:bg-primary/5"
                            >
                                <Checkbox
                                    :model-value="form.product_ids.includes(product.id)"
                                    @update:model-value="(checked) => toggleProduct(product.id, checked === true)"
                                />
                                {{ product.name }}
                            </Label>
                        </div>
                    </div>
                    <InputError :message="form.errors.product_ids" />
                </CardContent>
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
                            <span class="block font-medium">Active</span>
                            <span class="text-xs text-muted-foreground">Inactive addons aren't sold.</span>
                        </span>
                        <Switch v-model="form.is_active" />
                    </Label>
                    <div class="grid content-start gap-2">
                        <Label for="sort_order">Sort order</Label>
                        <Input id="sort_order" v-model.number="form.sort_order" type="number" min="0" />
                        <InputError :message="form.errors.sort_order" />
                    </div>
                </CardContent>
            </Card>
            <div class="flex gap-2 lg:sticky lg:top-20">
                <Button type="submit" class="flex-1" :disabled="form.processing">
                    <LoaderCircle v-if="form.processing" class="animate-spin" />
                    {{ addon ? 'Save changes' : 'Create addon' }}
                </Button>
                <Button variant="outline" as-child><Link href="/admin/addons">Cancel</Link></Button>
            </div>
        </div>
    </form>
</template>
