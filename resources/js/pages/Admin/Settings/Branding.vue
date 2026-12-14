<script setup lang="ts">
import { Link, useForm, usePage } from '@inertiajs/vue3';
import { Check, LoaderCircle } from '@lucide/vue';
import { onBeforeUnmount, watch } from 'vue';

import ImageUpload from '@/components/ImageUpload.vue';
import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { useAppearance } from '@/lib/appearance';
import { applyThemePreset } from '@/lib/theme';
import { cn } from '@/lib/utils';
import type { ThemePreset } from '@/types';

defineOptions({ layout: AdminLayout });

interface Branding {
    store_name: string;
    theme: ThemePreset;
    logo_url: string | null;
    icon_url: string | null;
    favicon_url: string | null;
}

const props = defineProps<{ branding: Branding }>();

const page = usePage();
const { appearance } = useAppearance();

const presets: { value: ThemePreset; label: string }[] = [
    { value: 'ember', label: 'Ember' },
    { value: 'violet', label: 'Violet' },
    { value: 'emerald', label: 'Emerald' },
    { value: 'crimson', label: 'Crimson' },
    { value: 'amber', label: 'Amber' },
    { value: 'ocean', label: 'Ocean' },
];

const form = useForm({
    store_name: props.branding.store_name,
    theme: props.branding.theme,
    logo: null as File | null,
    icon: null as File | null,
    favicon: null as File | null,
    remove_logo: false,
    remove_icon: false,
    remove_favicon: false,
});

watch(() => form.theme, applyThemePreset);

onBeforeUnmount(() => applyThemePreset(page.props.branding?.theme ?? 'ember'));

function submit() {
    form.put('/admin/settings/branding', {
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => form.reset('logo', 'icon', 'favicon', 'remove_logo', 'remove_icon', 'remove_favicon'),
    });
}
</script>

<template>
    <PageHeader title="Branding" description="Your store's name, logo, and colors, shown on every page.">
        <template #actions>
            <Button variant="outline" as-child><Link href="/admin/settings">All settings</Link></Button>
        </template>
    </PageHeader>

    <form class="grid max-w-4xl gap-6" @submit.prevent="submit">
        <Card>
            <CardHeader>
                <CardTitle>Identity</CardTitle>
            </CardHeader>
            <CardContent class="grid gap-6">
                <div class="grid max-w-md gap-2">
                    <Label for="store_name">Store name</Label>
                    <Input id="store_name" v-model="form.store_name" required maxlength="64" />
                    <InputError :message="form.errors.store_name" />
                </div>
                <div class="grid gap-6 md:grid-cols-3">
                    <div class="grid content-start gap-2">
                        <Label for="logo">Logo</Label>
                        <ImageUpload
                            id="logo"
                            v-model:file="form.logo"
                            v-model:remove="form.remove_logo"
                            :current-url="branding.logo_url"
                            preview-class="w-24"
                            hint="Replaces the icon and name in the header. Up to 2 MB."
                        />
                        <InputError :message="form.errors.logo" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="icon">Icon</Label>
                        <ImageUpload
                            id="icon"
                            v-model:file="form.icon"
                            v-model:remove="form.remove_icon"
                            :current-url="branding.icon_url"
                            hint="Square, shown next to the name. Up to 1 MB."
                        />
                        <InputError :message="form.errors.icon" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="favicon">Favicon</Label>
                        <ImageUpload
                            id="favicon"
                            v-model:file="form.favicon"
                            v-model:remove="form.remove_favicon"
                            :current-url="branding.favicon_url"
                            hint="The browser tab icon. PNG, up to 512 KB."
                        />
                        <InputError :message="form.errors.favicon" />
                    </div>
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Theme</CardTitle>
                <CardDescription
                    >The two signal colors across the store, dashboard, and admin. Previewed live.</CardDescription
                >
            </CardHeader>
            <CardContent>
                <div role="radiogroup" aria-label="Theme" class="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-6">
                    <button
                        v-for="preset in presets"
                        :key="preset.value"
                        type="button"
                        role="radio"
                        :aria-checked="form.theme === preset.value"
                        :data-theme="preset.value"
                        :class="
                            cn(
                                'group flex flex-col gap-3 rounded-lg border bg-card p-3 text-left text-card-foreground transition-colors hover:border-primary/60',
                                appearance === 'dark' && 'dark',
                                form.theme === preset.value && 'border-primary ring-2 ring-primary/30',
                            )
                        "
                        @click="form.theme = preset.value"
                    >
                        <span class="flex items-center gap-1.5">
                            <span class="size-6 rounded-sm bg-primary" />
                            <span class="size-6 rounded-sm bg-answer" />
                        </span>
                        <span
                            class="h-6 rounded bg-primary text-center text-xs leading-6 font-medium text-primary-foreground"
                        >
                            Button
                        </span>
                        <span class="flex items-center justify-between text-sm font-medium">
                            {{ preset.label }}
                            <Check v-if="form.theme === preset.value" class="size-4 text-primary" />
                        </span>
                    </button>
                </div>
                <InputError :message="form.errors.theme" />
            </CardContent>
        </Card>

        <div>
            <Button type="submit" :disabled="form.processing">
                <LoaderCircle v-if="form.processing" class="animate-spin" />
                Save branding
            </Button>
        </div>
    </form>
</template>
