<script setup lang="ts">
import { CircleCheck, CircleX, LoaderCircle, X } from '@lucide/vue';

import { Button } from '@/components/ui/button';
import { formatBytes, type QueuedUpload } from '@/lib/files';

defineProps<{ uploads: QueuedUpload[] }>();
defineEmits<{ dismiss: [id: number] }>();
</script>

<template>
    <ul class="divide-y rounded-lg border bg-card text-sm" aria-label="Uploads" aria-live="polite">
        <li v-for="upload in uploads" :key="upload.id" class="flex items-center gap-3 px-3 py-2">
            <CircleCheck v-if="upload.status === 'done'" class="size-4 shrink-0 text-success" aria-hidden="true" />
            <CircleX
                v-else-if="upload.status === 'failed'"
                class="size-4 shrink-0 text-destructive"
                aria-hidden="true"
            />
            <LoaderCircle v-else class="size-4 shrink-0 animate-spin text-muted-foreground" aria-hidden="true" />
            <div class="min-w-0 flex-1">
                <div class="flex items-baseline justify-between gap-3">
                    <p class="truncate font-medium">{{ upload.file.name }}</p>
                    <p class="shrink-0 text-xs text-muted-foreground tabular-nums">
                        <template v-if="upload.status === 'uploading'">{{ upload.progress }}% · </template>
                        {{ formatBytes(upload.file.size) }}
                    </p>
                </div>
                <p v-if="upload.error" class="text-xs text-destructive">{{ upload.error }}</p>
                <div
                    v-else-if="upload.status !== 'done'"
                    class="mt-1.5 h-1 overflow-hidden rounded-full bg-muted"
                    role="progressbar"
                    :aria-valuenow="upload.progress"
                    aria-valuemin="0"
                    aria-valuemax="100"
                    :aria-label="`Uploading ${upload.file.name}`"
                >
                    <div
                        class="h-full rounded-full bg-primary transition-[width]"
                        :style="{ width: `${upload.progress}%` }"
                    />
                </div>
            </div>
            <Button
                v-if="upload.status === 'failed'"
                variant="ghost"
                size="icon-xs"
                class="text-muted-foreground"
                :aria-label="`Dismiss ${upload.file.name}`"
                @click="$emit('dismiss', upload.id)"
            >
                <X />
            </Button>
        </li>
    </ul>
</template>
