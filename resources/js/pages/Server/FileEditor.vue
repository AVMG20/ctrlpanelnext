<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ArrowLeft, Download, FileWarning, LoaderCircle, Save } from '@lucide/vue';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { toast } from 'vue-sonner';

import { Button } from '@/components/ui/button';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { downloadUrl, entryIcon, folderUrl, formatBytes, parentOf } from '@/lib/files';
import { sendText } from '@/lib/http';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

type Document = { kind: 'text'; text: string } | { kind: 'binary' } | { kind: 'too_large' };

const props = defineProps<{
    server: ServerSummary;
    path: string;
    document: Document;
    restoring: boolean;
    limits: { editor_bytes: number; upload_bytes: number };
}>();

const name = computed(() => props.path.split('/').pop() ?? props.path);
const folder = computed(() => parentOf(props.path));
const icon = computed(() =>
    entryIcon({ name: name.value, path: props.path, kind: 'file', size: 0, mode: 0, modified_at: null }),
);
const indent = computed(() => (/\.(ya?ml|json)$/i.test(name.value) ? '  ' : '    '));

const initial = props.document.kind === 'text' ? props.document.text : '';
const text = ref(initial);
const saved = ref(initial);
const saving = ref(false);
const editor = ref<HTMLTextAreaElement | null>(null);
const gutter = ref<HTMLElement | null>(null);
const isMac = ref(false);

const dirty = computed(() => text.value !== saved.value);
const lineCount = computed(() => text.value.split('\n').length);
const bytes = computed(() => new TextEncoder().encode(text.value).length);
const tooLarge = computed(() => bytes.value > props.limits.editor_bytes);

async function save() {
    if (saving.value || !dirty.value || tooLarge.value || props.restoring || props.document.kind !== 'text') {
        return;
    }

    saving.value = true;
    const contents = text.value;

    try {
        await sendText('PUT', `/servers/${props.server.uuid}/files?path=${encodeURIComponent(props.path)}`, contents);
        saved.value = contents;
        toast.success(`Saved ${name.value}.`);
    } catch (error) {
        toast.error((error as Error).message);
    } finally {
        saving.value = false;
    }
}

function keydown(event: KeyboardEvent) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        void save();
    }
}

function indentSelection(event: KeyboardEvent) {
    if (event.key !== 'Tab' || event.shiftKey || event.metaKey || event.ctrlKey || event.altKey) {
        return;
    }

    event.preventDefault();

    if (!document.execCommand('insertText', false, indent.value)) {
        const area = event.target as HTMLTextAreaElement;
        area.setRangeText(indent.value, area.selectionStart, area.selectionEnd, 'end');
        text.value = area.value;
    }
}

function syncGutter() {
    if (gutter.value && editor.value) {
        gutter.value.scrollTop = editor.value.scrollTop;
    }
}

function warnBeforeUnload(event: BeforeUnloadEvent) {
    if (dirty.value) {
        event.preventDefault();
    }
}

let stopGuard: (() => void) | undefined;

onMounted(() => {
    isMac.value = /Mac|iPhone|iPad/.test(navigator.platform);
    window.addEventListener('keydown', keydown);
    window.addEventListener('beforeunload', warnBeforeUnload);
    stopGuard = router.on('before', (event) => {
        if (
            dirty.value &&
            event.detail.visit.method === 'get' &&
            !window.confirm('Leave without saving your changes?')
        ) {
            event.preventDefault();
        }
    });
    editor.value?.focus({ preventScroll: true });
});

onBeforeUnmount(() => {
    window.removeEventListener('keydown', keydown);
    window.removeEventListener('beforeunload', warnBeforeUnload);
    stopGuard?.();
});
</script>

<template>
    <div class="flex flex-col gap-4">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div class="flex min-w-0 items-center gap-2">
                <Button variant="ghost" size="icon-sm" as-child class="-ml-2 shrink-0 text-muted-foreground">
                    <Link
                        :href="folderUrl(server.uuid, folder)"
                        :aria-label="`Back to ${folder === '' ? 'files' : folder}`"
                    >
                        <ArrowLeft />
                    </Link>
                </Button>
                <component :is="icon" class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
                <h2 class="min-w-0 truncate font-mono text-sm">
                    <span v-if="folder" class="text-muted-foreground">{{ folder }}/</span>
                    <span class="font-semibold">{{ name }}</span>
                </h2>
                <span
                    v-if="dirty"
                    class="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-warning/30 bg-warning/10 px-2 py-0.5 text-xs font-medium text-warning"
                >
                    <span class="size-1.5 rounded-full bg-warning" aria-hidden="true" /> Unsaved
                </span>
            </div>
            <div class="flex items-center gap-2">
                <Button variant="outline" size="sm" as-child>
                    <a :href="downloadUrl(server.uuid, path)" download><Download /> Download</a>
                </Button>
                <Button
                    v-if="document.kind === 'text'"
                    size="sm"
                    :disabled="!dirty || saving || tooLarge || restoring"
                    @click="save"
                >
                    <LoaderCircle v-if="saving" class="animate-spin" />
                    <Save v-else />
                    Save
                    <kbd
                        class="ml-1 hidden rounded border border-primary-foreground/30 px-1 font-sans text-[10px] leading-4 opacity-80 sm:inline"
                    >
                        {{ isMac ? '⌘' : 'Ctrl' }} S
                    </kbd>
                </Button>
            </div>
        </div>

        <p
            v-if="restoring"
            class="rounded-lg border border-info/30 bg-info/10 px-4 py-3 text-sm text-muted-foreground"
            role="status"
        >
            <span class="font-medium text-foreground">A backup is being restored.</span> Saving is paused until the
            restore is done, and the restore replaces this file.
        </p>
        <div
            v-if="document.kind === 'text'"
            class="overflow-hidden rounded-lg border bg-card focus-within:border-ring/60"
        >
            <div class="flex h-[max(24rem,calc(100dvh-22rem))]">
                <div
                    ref="gutter"
                    class="hidden w-12 shrink-0 overflow-hidden border-r bg-muted/30 py-3 pr-2 text-right font-mono text-xs leading-5 text-muted-foreground/70 tabular-nums select-none sm:block"
                    aria-hidden="true"
                >
                    <div v-for="line in lineCount" :key="line">{{ line }}</div>
                </div>
                <textarea
                    ref="editor"
                    v-model="text"
                    :aria-label="`Contents of ${name}`"
                    wrap="off"
                    spellcheck="false"
                    autocapitalize="off"
                    autocomplete="off"
                    class="min-w-0 flex-1 resize-none bg-transparent p-3 font-mono text-xs leading-5 text-foreground outline-none"
                    @scroll="syncGutter"
                    @keydown="indentSelection"
                />
            </div>
            <div
                class="flex items-center justify-between gap-3 border-t px-3 py-1.5 text-xs text-muted-foreground tabular-nums"
            >
                <span>{{ lineCount }} {{ lineCount === 1 ? 'line' : 'lines' }} · {{ formatBytes(bytes) }}</span>
                <span v-if="tooLarge" class="text-destructive"
                    >Over the {{ formatBytes(limits.editor_bytes) }} editor limit</span
                >
                <span v-else-if="dirty">Unsaved changes</span>
                <span v-else>Saved</span>
            </div>
        </div>

        <div v-else class="flex flex-col items-center gap-3 rounded-lg border bg-card px-6 py-14 text-center">
            <FileWarning class="size-7 text-muted-foreground" aria-hidden="true" />
            <p class="font-medium">
                {{ document.kind === 'too_large' ? 'This file is too large to edit here' : 'This file isn’t text' }}
            </p>
            <p class="max-w-md text-sm text-muted-foreground">
                {{
                    document.kind === 'too_large'
                        ? `The editor opens files up to ${formatBytes(limits.editor_bytes)}. Download it to edit it on your computer, then upload it again.`
                        : 'It looks like a binary file, such as a world region, a jar, or an image. Download it to open it with the right program.'
                }}
            </p>
            <div class="flex gap-2">
                <Button variant="outline" size="sm" as-child>
                    <Link :href="folderUrl(server.uuid, folder)">Back to the folder</Link>
                </Button>
                <Button size="sm" as-child>
                    <a :href="downloadUrl(server.uuid, path)" download><Download /> Download</a>
                </Button>
            </div>
        </div>
    </div>
</template>
