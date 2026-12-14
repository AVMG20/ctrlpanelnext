<script setup lang="ts">
import { CircleAlert, CircleCheck, LoaderCircle, PencilLine } from '@lucide/vue';
import { useMounted } from '@vueuse/core';
import { computed } from 'vue';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import type { DraftStatus } from '@/lib/drafts';

const props = defineProps<{
    status: DraftStatus;
    savedAt: Date | null;
    error: string | null;
    hasDraft: boolean;
}>();
const emit = defineEmits<{ discard: [] }>();

const mounted = useMounted();

const savedLabel = computed(() =>
    mounted.value && props.savedAt
        ? `Draft saved ${props.savedAt.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
        : 'Draft saved',
);
</script>

<template>
    <div class="flex min-h-5 items-center justify-between gap-3 text-xs text-muted-foreground">
        <p class="flex min-w-0 items-center gap-1.5" aria-live="polite">
            <template v-if="status === 'pending' || status === 'saving'">
                <LoaderCircle class="size-3.5 shrink-0 animate-spin" aria-hidden="true" /> Saving…
            </template>
            <template v-else-if="status === 'error'">
                <CircleAlert class="size-3.5 shrink-0 text-destructive" aria-hidden="true" />
                <span class="text-destructive">{{ error }}</span>
            </template>
            <template v-else-if="status === 'saved'">
                <PencilLine class="size-3.5 shrink-0" aria-hidden="true" />
                {{ savedLabel }}
            </template>
            <template v-else>
                <CircleCheck class="size-3.5 shrink-0 text-success" aria-hidden="true" /> All changes published
            </template>
        </p>
        <ConfirmDialog
            v-if="hasDraft"
            title="Discard this draft?"
            description="Your unpublished edits are deleted, and the form goes back to what customers see now."
            confirm-label="Discard draft"
            @confirm="emit('discard')"
        >
            <button
                type="button"
                class="shrink-0 font-medium text-foreground underline-offset-4 transition-colors hover:text-destructive hover:underline"
            >
                Discard draft
            </button>
        </ConfirmDialog>
    </div>
</template>
