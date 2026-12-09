<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { LoaderCircle, Pencil, Plus, SlidersHorizontal, Star, Trash2 } from '@lucide/vue';
import { ref } from 'vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import InputError from '@/components/InputError.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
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
import { Textarea } from '@/components/ui/textarea';
import type { AdminOptionValue, AdminProductOption, OptionKind, TemplateVariableChoice } from '@/types';

const props = defineProps<{
    productId: number;
    options: AdminProductOption[];
    variables: TemplateVariableChoice[];
}>();

const optionOpen = ref(false);
const editingOption = ref<AdminProductOption | null>(null);
const optionForm = useForm({
    name: '',
    description: '',
    kind: 'radio' as AdminProductOption['kind'],
    env_key: '',
    is_required: true,
    sort_order: 0,
});

function openOption(option: AdminProductOption | null) {
    editingOption.value = option;
    optionForm.clearErrors();
    optionForm.defaults({
        name: option?.name ?? '',
        description: option?.description ?? '',
        kind: option?.kind ?? 'radio',
        env_key: option?.env_key ?? props.variables[0]?.key ?? '',
        is_required: option?.is_required ?? true,
        sort_order: option?.sort_order ?? props.options.length,
    });
    optionForm.reset();
    optionOpen.value = true;
}

function saveOption() {
    const options = { errorBag: 'option', preserveScroll: true, onSuccess: () => (optionOpen.value = false) };

    if (editingOption.value) {
        optionForm.put(`/admin/product-options/${editingOption.value.id}`, options);
    } else {
        optionForm.post(`/admin/products/${props.productId}/options`, options);
    }
}

const valueOpen = ref(false);
const valueOption = ref<AdminProductOption | null>(null);
const editingValue = ref<AdminOptionValue | null>(null);
const valueForm = useForm({
    label: '',
    value: '',
    price_per_month: '0',
    is_default: false,
    sort_order: 0,
});

function openValue(option: AdminProductOption, value: AdminOptionValue | null) {
    valueOption.value = option;
    editingValue.value = value;
    valueForm.clearErrors();
    valueForm.defaults({
        label: value?.label ?? '',
        value: value?.value ?? '',
        price_per_month: value?.price_per_month_formatted ?? '0',
        is_default: value?.is_default ?? option.values.length === 0,
        sort_order: value?.sort_order ?? option.values.length,
    });
    valueForm.reset();
    valueOpen.value = true;
}

function saveValue() {
    const options = { errorBag: 'value', preserveScroll: true, onSuccess: () => (valueOpen.value = false) };

    if (editingValue.value) {
        valueForm.put(`/admin/product-option-values/${editingValue.value.id}`, options);
    } else if (valueOption.value) {
        valueForm.post(`/admin/product-options/${valueOption.value.id}/values`, options);
    }
}

function destroy(url: string) {
    router.delete(url, { preserveScroll: true });
}

const kindLabels: Record<OptionKind, string> = { radio: 'Cards', select: 'Dropdown', toggle: 'Switch' };

/** A switch has two values: the first is off, the second on. */
function isFull(option: AdminProductOption): boolean {
    return option.kind === 'toggle' && option.values.length >= 2;
}

function switchState(option: AdminProductOption, index: number): string | null {
    return option.kind === 'toggle' && index < 2 ? (index === 0 ? 'Off' : 'On') : null;
}

function variableLabel(key: string): string {
    return props.variables.find((variable) => variable.key === key)?.label ?? key;
}
</script>

<template>
    <Card>
        <CardHeader>
            <CardTitle>Configuration options</CardTitle>
            <CardDescription>
                Choices customers make when ordering, such as the server software. Each option writes the chosen value
                to one of the game template's variables.
            </CardDescription>
            <CardAction>
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    :disabled="variables.length === 0"
                    @click="openOption(null)"
                >
                    <Plus /> Add option
                </Button>
            </CardAction>
        </CardHeader>
        <CardContent class="flex flex-col gap-4">
            <p v-if="variables.length === 0" class="text-sm text-muted-foreground">
                This product's game template has no variables, so it can't have options.
            </p>
            <div
                v-else-if="options.length === 0"
                class="flex flex-col items-center gap-2 rounded-lg border border-dashed px-6 py-8 text-center"
            >
                <SlidersHorizontal class="size-5 text-muted-foreground" />
                <p class="text-sm text-muted-foreground">
                    No options yet. Every server of this plan is set up the same way.
                </p>
            </div>

            <div v-for="option in options" :key="option.id" class="rounded-lg border">
                <div class="flex flex-wrap items-start gap-3 border-b p-4">
                    <div class="min-w-0 flex-1">
                        <div class="flex flex-wrap items-center gap-2">
                            <p class="font-medium">{{ option.name }}</p>
                            <Badge variant="outline">{{ kindLabels[option.kind] }}</Badge>
                            <Badge v-if="option.is_required && option.kind !== 'toggle'" variant="secondary"
                                >Required</Badge
                            >
                        </div>
                        <p class="mt-1 text-xs text-muted-foreground">
                            Sets <code class="font-mono">{{ option.env_key }}</code> ({{
                                variableLabel(option.env_key)
                            }})
                        </p>
                    </div>
                    <div class="flex gap-1">
                        <Button
                            v-if="!isFull(option)"
                            type="button"
                            variant="ghost"
                            size="sm"
                            @click="openValue(option, null)"
                        >
                            <Plus /> Value
                        </Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="icon-sm"
                            :aria-label="`Edit ${option.name}`"
                            @click="openOption(option)"
                        >
                            <Pencil />
                        </Button>
                        <ConfirmDialog
                            :title="`Delete the ${option.name} option?`"
                            description="Its values are deleted too. Existing servers keep the configuration they were ordered with."
                            @confirm="destroy(`/admin/product-options/${option.id}`)"
                        >
                            <Button type="button" variant="ghost" size="icon-sm" :aria-label="`Delete ${option.name}`">
                                <Trash2 />
                            </Button>
                        </ConfirmDialog>
                    </div>
                </div>
                <ul v-if="option.values.length > 0" class="divide-y">
                    <li
                        v-for="(value, index) in option.values"
                        :key="value.id"
                        class="flex items-center gap-3 px-4 py-2.5 text-sm"
                    >
                        <Star
                            :class="value.is_default ? 'fill-primary text-primary' : 'text-transparent'"
                            class="size-3.5 shrink-0"
                            :aria-label="value.is_default ? 'Default' : undefined"
                        />
                        <span class="min-w-0 flex-1 truncate">
                            <Badge v-if="switchState(option, index)" variant="secondary" class="mr-1">{{
                                switchState(option, index)
                            }}</Badge>
                            {{ value.label }}
                            <code class="ml-1 font-mono text-xs text-muted-foreground">{{ value.value }}</code>
                        </span>
                        <span class="text-xs text-muted-foreground tabular-nums">
                            {{ value.price_per_month > 0 ? `+${value.price_per_month_formatted} / mo` : 'Included' }}
                        </span>
                        <Button
                            type="button"
                            variant="ghost"
                            size="icon-xs"
                            :aria-label="`Edit ${value.label}`"
                            @click="openValue(option, value)"
                        >
                            <Pencil />
                        </Button>
                        <ConfirmDialog
                            :title="`Delete ${value.label}?`"
                            description="Customers can no longer choose it."
                            @confirm="destroy(`/admin/product-option-values/${value.id}`)"
                        >
                            <Button type="button" variant="ghost" size="icon-xs" :aria-label="`Delete ${value.label}`">
                                <Trash2 />
                            </Button>
                        </ConfirmDialog>
                    </li>
                </ul>
                <p v-else-if="option.kind !== 'toggle'" class="px-4 py-3 text-sm text-muted-foreground">
                    Add at least one value customers can pick.
                </p>
                <p
                    v-if="option.kind === 'toggle' && option.values.length !== 2"
                    class="border-t px-4 py-3 text-sm text-warning"
                >
                    A switch needs two values: the first is off, the second on. Until then it's shown as cards.
                </p>
            </div>
        </CardContent>
    </Card>

    <Dialog v-model:open="optionOpen">
        <DialogContent class="sm:max-w-lg">
            <form class="grid gap-4" @submit.prevent="saveOption">
                <DialogHeader>
                    <DialogTitle>{{ editingOption ? `Edit ${editingOption.name}` : 'Add an option' }}</DialogTitle>
                    <DialogDescription>Customers see the name and description on the order page.</DialogDescription>
                </DialogHeader>
                <div class="grid gap-2">
                    <Label for="option_name">Name</Label>
                    <Input id="option_name" v-model="optionForm.name" required placeholder="Server software" />
                    <InputError :message="optionForm.errors.name" />
                </div>
                <div class="grid gap-2">
                    <Label for="option_description">Description</Label>
                    <Textarea id="option_description" v-model="optionForm.description" rows="2" />
                    <InputError :message="optionForm.errors.description" />
                </div>
                <div class="grid gap-4 sm:grid-cols-2">
                    <div class="grid gap-2">
                        <Label for="option_kind">Shown as</Label>
                        <Select v-model="optionForm.kind">
                            <SelectTrigger id="option_kind" class="w-full"><SelectValue /></SelectTrigger>
                            <SelectContent>
                                <SelectItem value="radio">Cards</SelectItem>
                                <SelectItem value="select">Dropdown</SelectItem>
                                <SelectItem value="toggle">Switch (two values)</SelectItem>
                            </SelectContent>
                        </Select>
                        <InputError :message="optionForm.errors.kind" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="option_env_key">Template variable</Label>
                        <Select v-model="optionForm.env_key">
                            <SelectTrigger id="option_env_key" class="w-full"
                                ><SelectValue placeholder="Choose…"
                            /></SelectTrigger>
                            <SelectContent>
                                <SelectItem v-for="variable in variables" :key="variable.key" :value="variable.key">
                                    {{ variable.label }}
                                    <span class="font-mono text-xs text-muted-foreground">{{ variable.key }}</span>
                                </SelectItem>
                            </SelectContent>
                        </Select>
                        <InputError :message="optionForm.errors.env_key" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="option_sort_order">Sort order</Label>
                        <Input id="option_sort_order" v-model.number="optionForm.sort_order" type="number" min="0" />
                        <InputError :message="optionForm.errors.sort_order" />
                    </div>
                    <Label
                        v-if="optionForm.kind !== 'toggle'"
                        class="flex items-center justify-between gap-3 self-end rounded-md border px-3 py-2 font-normal"
                    >
                        Required
                        <Switch v-model="optionForm.is_required" />
                    </Label>
                </div>
                <DialogFooter>
                    <Button type="button" variant="outline" @click="optionOpen = false">Cancel</Button>
                    <Button type="submit" :disabled="optionForm.processing">
                        <LoaderCircle v-if="optionForm.processing" class="animate-spin" />
                        {{ editingOption ? 'Save option' : 'Add option' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>

    <Dialog v-model:open="valueOpen">
        <DialogContent class="sm:max-w-lg">
            <form class="grid gap-4" @submit.prevent="saveValue">
                <DialogHeader>
                    <DialogTitle>{{
                        editingValue ? `Edit ${editingValue.label}` : `Add a value to ${valueOption?.name}`
                    }}</DialogTitle>
                    <DialogDescription>
                        The value is written to <code class="font-mono">{{ valueOption?.env_key }}</code> when chosen.
                    </DialogDescription>
                </DialogHeader>
                <div class="grid gap-4 sm:grid-cols-2">
                    <div class="grid gap-2">
                        <Label for="value_label">Label</Label>
                        <Input id="value_label" v-model="valueForm.label" required placeholder="Paper" />
                        <InputError :message="valueForm.errors.label" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="value_value">Value</Label>
                        <Input
                            id="value_value"
                            v-model="valueForm.value"
                            required
                            class="font-mono"
                            placeholder="PAPER"
                        />
                        <InputError :message="valueForm.errors.value" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="value_price">Extra credits / month</Label>
                        <Input id="value_price" v-model="valueForm.price_per_month" inputmode="decimal" required />
                        <InputError :message="valueForm.errors.price_per_month" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="value_sort_order">Sort order</Label>
                        <Input id="value_sort_order" v-model.number="valueForm.sort_order" type="number" min="0" />
                        <InputError :message="valueForm.errors.sort_order" />
                    </div>
                </div>
                <Label class="flex items-center justify-between gap-3 rounded-md border px-3 py-2 font-normal">
                    <span>
                        <span class="block">Default choice</span>
                        <span class="text-xs text-muted-foreground">Preselected on the order page.</span>
                    </span>
                    <Switch v-model="valueForm.is_default" />
                </Label>
                <DialogFooter>
                    <Button type="button" variant="outline" @click="valueOpen = false">Cancel</Button>
                    <Button type="submit" :disabled="valueForm.processing">
                        <LoaderCircle v-if="valueForm.processing" class="animate-spin" />
                        {{ editingValue ? 'Save value' : 'Add value' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
