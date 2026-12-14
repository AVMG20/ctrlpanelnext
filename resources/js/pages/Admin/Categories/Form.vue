<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ExternalLink, LoaderCircle } from '@lucide/vue';
import { ref, watch } from 'vue';

import DraftStatus from '@/components/admin/DraftStatus.vue';
import ImageUpload from '@/components/ImageUpload.vue';
import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import RichTextEditor from '@/components/RichTextEditor.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { categoryIcons, isIconImage } from '@/lib/category-icons';
import { useDraft } from '@/lib/drafts';
import { slugify } from '@/lib/slug';
import { cn } from '@/lib/utils';

defineOptions({ layout: AdminLayout });

interface Category {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    icon: string | null;
    image_url: string | null;
    is_visible: boolean;
    content_before: string | null;
    content_after: string | null;
}

/** The form as the admin left it, autosaved but not yet published. */
interface CategoryDraft {
    name: string | null;
    slug: string | null;
    description: string | null;
    icon: string | null;
    is_visible: boolean;
    content_before: string | null;
    content_after: string | null;
    remove_image: boolean;
}

const props = defineProps<{
    category: Category | null;
    draft?: CategoryDraft | null;
    draft_saved_at?: string | null;
}>();

const source: CategoryDraft = props.draft ?? {
    name: props.category?.name ?? '',
    slug: props.category?.slug ?? '',
    description: props.category?.description ?? '',
    icon: props.category?.icon ?? 'gamepad-2',
    is_visible: props.category?.is_visible ?? true,
    content_before: props.category?.content_before ?? null,
    content_after: props.category?.content_after ?? null,
    remove_image: false,
};

const form = useForm({
    name: source.name ?? '',
    slug: source.slug ?? '',
    description: source.description ?? '',
    icon: source.icon ?? 'gamepad-2',
    is_visible: source.is_visible,
    content_before: source.content_before,
    content_after: source.content_after,
    image: null as File | null,
    remove_image: source.remove_image,
});

const draft = props.category
    ? useDraft({
          url: `/admin/categories/${props.category.id}/draft`,
          payload: () => {
              const { image: _image, ...fields } = form.data();

              return fields;
          },
          savedAt: props.draft_saved_at ?? null,
      })
    : null;

const bundledIcon = isIconImage(props.category?.icon) ? props.category.icon : null;

const slugEdited = ref(props.category !== null);
watch(
    () => form.name,
    (name) => {
        if (!slugEdited.value) {
            form.slug = slugify(name);
        }
    },
);

function submit() {
    if (props.category) {
        draft?.pause();
        form.put(`/admin/categories/${props.category.id}`, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => draft?.published(),
            onError: () => draft?.resume(),
        });
    } else {
        form.post('/admin/categories', { forceFormData: true, preserveScroll: true });
    }
}
</script>

<template>
    <PageHeader
        :title="category ? `Edit ${category.name}` : 'New category'"
        description="Categories group your products by game on the storefront."
    >
        <template v-if="draft" #actions>
            <Button variant="outline" @click="draft.openPreview()"><ExternalLink /> Preview</Button>
        </template>
    </PageHeader>

    <form class="grid gap-6 lg:grid-cols-[1fr_20rem]" @submit.prevent="submit">
        <div class="flex min-w-0 flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>Details</CardTitle>
                    <CardDescription>The name and address customers see.</CardDescription>
                </CardHeader>
                <CardContent class="grid gap-4 sm:grid-cols-2">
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
                        <p class="text-xs text-muted-foreground">/store/{{ form.slug || '…' }}</p>
                        <InputError :message="form.errors.slug" />
                    </div>
                    <div class="grid gap-2 sm:col-span-2">
                        <Label for="description">Short description</Label>
                        <Textarea id="description" v-model="form.description" rows="2" />
                        <InputError :message="form.errors.description" />
                    </div>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Page content</CardTitle>
                    <CardDescription>Shown above and below the category's plans.</CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-5">
                    <div class="grid content-start gap-2">
                        <Label for="content_before">Before the plans</Label>
                        <RichTextEditor
                            id="content_before"
                            v-model="form.content_before"
                            :invalid="!!form.errors.content_before"
                        />
                        <InputError :message="form.errors.content_before" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="content_after">After the plans</Label>
                        <RichTextEditor
                            id="content_after"
                            v-model="form.content_after"
                            :invalid="!!form.errors.content_after"
                        />
                        <InputError :message="form.errors.content_after" />
                    </div>
                </CardContent>
            </Card>
        </div>

        <div class="flex flex-col gap-6">
            <Card>
                <CardHeader>
                    <CardTitle>Visibility</CardTitle>
                </CardHeader>
                <CardContent>
                    <Label class="flex items-center justify-between gap-4 font-normal">
                        <span>
                            <span class="block font-medium">Show on the storefront</span>
                            <span class="text-xs text-muted-foreground">Hidden categories 404 for customers.</span>
                        </span>
                        <Switch v-model="form.is_visible" />
                    </Label>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>Icon and banner</CardTitle>
                    <CardDescription
                        >The icon marks the game in lists; the banner heads its store pages.</CardDescription
                    >
                </CardHeader>
                <CardContent class="flex flex-col gap-5">
                    <div role="radiogroup" aria-label="Icon" class="grid grid-cols-6 gap-1.5">
                        <button
                            v-if="bundledIcon"
                            type="button"
                            role="radio"
                            :aria-checked="form.icon === bundledIcon"
                            aria-label="Game art"
                            title="Game art"
                            :class="
                                cn(
                                    'flex aspect-square items-center justify-center overflow-hidden rounded-md border transition-colors hover:border-primary/50',
                                    form.icon === bundledIcon && 'border-primary ring-1 ring-primary/40',
                                )
                            "
                            @click="form.icon = bundledIcon"
                        >
                            <img :src="bundledIcon" alt="" class="size-full object-cover" />
                        </button>
                        <button
                            v-for="(icon, name) in categoryIcons"
                            :key="name"
                            type="button"
                            role="radio"
                            :aria-checked="form.icon === name"
                            :aria-label="String(name)"
                            :title="String(name)"
                            :class="
                                cn(
                                    'flex aspect-square items-center justify-center rounded-md border text-muted-foreground transition-colors hover:border-primary/50 hover:text-foreground',
                                    form.icon === name && 'border-primary bg-primary/10 text-primary',
                                )
                            "
                            @click="form.icon = String(name)"
                        >
                            <component :is="icon" class="size-4" />
                        </button>
                    </div>
                    <InputError :message="form.errors.icon" />
                    <div class="grid content-start gap-2">
                        <Label for="image">Banner</Label>
                        <ImageUpload
                            id="image"
                            v-model:file="form.image"
                            v-model:remove="form.remove_image"
                            :current-url="category?.image_url ?? null"
                            hint="PNG, JPG, or WebP up to 2 MB, in 16:9 (such as 1280 × 720)."
                        />
                        <p v-if="category && form.image" class="text-xs text-muted-foreground">
                            A new banner isn’t part of the draft; it goes live when you save changes.
                        </p>
                        <InputError :message="form.errors.image" />
                    </div>
                </CardContent>
            </Card>

            <div class="flex flex-col gap-3 lg:sticky lg:top-20">
                <div class="flex gap-2">
                    <Button type="submit" class="flex-1" :disabled="form.processing">
                        <LoaderCircle v-if="form.processing" class="animate-spin" />
                        {{ category ? 'Save changes' : 'Create category' }}
                    </Button>
                    <Button variant="outline" as-child><Link href="/admin/categories">Cancel</Link></Button>
                </div>
                <DraftStatus
                    v-if="draft"
                    :status="draft.status.value"
                    :saved-at="draft.savedAt.value"
                    :error="draft.error.value"
                    :has-draft="draft.hasDraft.value"
                    @discard="draft.discard()"
                />
            </div>
        </div>
    </form>
</template>
