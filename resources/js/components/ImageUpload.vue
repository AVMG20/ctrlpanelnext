<script setup lang="ts">
import { ImageOff, Upload, X } from '@lucide/vue';
import { computed, onBeforeUnmount, ref, watch } from 'vue';

import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

const props = defineProps<{ id: string; currentUrl: string | null; hint?: string; previewClass?: string }>();
const file = defineModel<File | null>('file', { default: null });
const remove = defineModel<boolean>('remove', { default: false });

const input = ref<HTMLInputElement | null>(null);
const objectUrl = ref<string | null>(null);

watch(file, (value) => {
    if (objectUrl.value) {
        URL.revokeObjectURL(objectUrl.value);
    }

    objectUrl.value = value ? URL.createObjectURL(value) : null;
});

onBeforeUnmount(() => {
    if (objectUrl.value) {
        URL.revokeObjectURL(objectUrl.value);
    }
});

const preview = computed(() => objectUrl.value ?? (remove.value ? null : props.currentUrl));

function choose(event: Event) {
    const chosen = (event.target as HTMLInputElement).files?.[0] ?? null;

    file.value = chosen;
    if (chosen) {
        remove.value = false;
    }
}

function clear() {
    file.value = null;
    remove.value = props.currentUrl !== null;

    if (input.value) {
        input.value.value = '';
    }
}
</script>

<template>
    <div class="flex items-center gap-4">
        <div
            :class="
                cn(
                    'flex size-16 shrink-0 items-center justify-center overflow-hidden rounded-lg border bg-muted/40',
                    previewClass,
                )
            "
        >
            <img v-if="preview" :src="preview" alt="" class="size-full object-contain" />
            <ImageOff v-else class="size-5 text-muted-foreground" />
        </div>
        <div class="flex min-w-0 flex-col gap-1.5">
            <div class="flex flex-wrap gap-2">
                <Button type="button" variant="outline" size="sm" @click="input?.click()">
                    <Upload /> {{ preview ? 'Replace' : 'Upload' }}
                </Button>
                <Button v-if="preview" type="button" variant="ghost" size="sm" @click="clear"> <X /> Remove </Button>
            </div>
            <p v-if="hint" class="text-xs text-muted-foreground">{{ hint }}</p>
        </div>
        <input
            :id="id"
            ref="input"
            type="file"
            accept="image/png,image/jpeg,image/webp,image/gif"
            class="sr-only"
            @change="choose"
        />
    </div>
</template>
