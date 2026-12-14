<script setup lang="ts">
import { router, useHttp } from '@inertiajs/vue3';
import { ArrowLeft, FileJson, Info, LoaderCircle, ShieldAlert, TriangleAlert, Upload } from '@lucide/vue';
import { computed, ref, watch } from 'vue';

import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

interface ImportPreview {
    template: string;
    name: string;
    slug: string;
    description: string | null;
    image: string;
    images: number;
    variables: number;
    editable: number;
    order_options: { label: string; choices: number; required: boolean }[];
    run_as_root: boolean;
    capabilities: string[];
    existing: { id: number; name: string; products_count: number } | null;
    orphaned_options: string[];
}

type Source = 'file' | 'paste' | 'url';

const MAX_BYTES = 256 * 1024;

const open = ref(false);
const source = ref<Source>('file');
const fileName = ref<string | null>(null);
const fileText = ref<string | null>(null);
const fileSize = ref(0);
const pasted = ref('');
const url = ref('');
const dragging = ref(false);
const problems = ref<[string, string][]>([]);
const preview = ref<ImportPreview | null>(null);
const importing = ref(false);

const http = useHttp<{ template: string | null; url: string | null }, ImportPreview>({ template: null, url: null });
http.withAllErrors();

const ready = computed(
    () =>
        ({
            file: fileText.value !== null,
            paste: pasted.value.trim() !== '',
            url: url.value.trim() !== '',
        })[source.value],
);

watch(open, (isOpen) => {
    if (!isOpen) {
        reset();
    }
});

watch([source, pasted, url], () => {
    problems.value = [];
});

function reset() {
    source.value = 'file';
    fileName.value = null;
    fileText.value = null;
    pasted.value = '';
    url.value = '';
    problems.value = [];
    preview.value = null;
}

async function readFile(file: File | undefined) {
    problems.value = [];
    if (!file) {
        return;
    }

    fileName.value = file.name;
    fileSize.value = file.size;
    fileText.value = null;
    if (file.size > MAX_BYTES) {
        problems.value = [['template', 'The file is larger than 256 KB.']];

        return;
    }

    fileText.value = await file.text();
}

function onDrop(event: DragEvent) {
    dragging.value = false;
    void readFile(event.dataTransfer?.files[0]);
}

async function check() {
    problems.value = [];
    http.template = source.value === 'url' ? null : source.value === 'file' ? fileText.value : pasted.value;
    http.url = source.value === 'url' ? url.value.trim() : null;

    try {
        await http.post('/admin/game-template-previews', {
            onSuccess: (response) => {
                preview.value = response;
            },
            onError: (errors) => {
                problems.value = flatten(errors);
            },
            onHttpException: () => {
                problems.value = [['template', 'The template couldn’t be checked. Try again in a moment.']];

                return false;
            },
        });
    } catch {
        if (problems.value.length === 0) {
            problems.value = [['template', 'Couldn’t reach the server. Check your connection and try again.']];
        }
    }
}

function confirm() {
    if (!preview.value) {
        return;
    }

    router.post(
        '/admin/game-template-imports',
        { template: preview.value.template },
        {
            preserveScroll: true,
            onStart: () => (importing.value = true),
            onFinish: () => (importing.value = false),
            onSuccess: () => (open.value = false),
            onError: (errors) => {
                problems.value = flatten(errors);
                preview.value = null;
            },
        },
    );
}

function flatten(errors: Record<string, string | string[]>): [string, string][] {
    return Object.entries(errors).flatMap(([path, messages]) =>
        (Array.isArray(messages) ? messages : [messages]).map((message): [string, string] => [path, message]),
    );
}

/** Problems with the input itself rather than a field in the file. */
function isGeneral(path: string) {
    return path === 'template' || path === 'url';
}

const heading = computed(() => {
    if (problems.value.every(([path]) => isGeneral(path))) {
        return 'This couldn’t be checked';
    }

    return problems.value.length === 1
        ? 'The template has a problem'
        : `The template has ${problems.value.length} problems`;
});

/** Splits a message at its backticks, so odd parts render as code. */
function segments(message: string) {
    return message.split('`');
}

function formatSize(bytes: number) {
    return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`;
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogTrigger as-child>
            <slot />
        </DialogTrigger>
        <DialogContent class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl">
            <DialogHeader>
                <DialogTitle>{{ preview ? 'Review the import' : 'Import a template' }}</DialogTitle>
                <DialogDescription v-if="!preview">
                    A <code class="font-mono text-xs">ctrlpanel-template/1</code> JSON file, like the ones in the
                    <code class="font-mono text-xs">templates</code> folder. A file whose slug already exists updates
                    that template.
                </DialogDescription>
                <DialogDescription v-else>Check what the file sets up before saving it.</DialogDescription>
            </DialogHeader>

            <template v-if="preview">
                <div class="grid gap-4">
                    <div class="rounded-lg border">
                        <div class="border-b px-4 py-3">
                            <p class="font-medium">{{ preview.name }}</p>
                            <p class="font-mono text-xs text-muted-foreground">{{ preview.slug }}</p>
                            <p v-if="preview.description" class="mt-1.5 text-sm text-muted-foreground">
                                {{ preview.description }}
                            </p>
                        </div>
                        <dl
                            class="grid gap-x-6 gap-y-1 px-4 py-3 text-sm sm:grid-cols-[auto_1fr] sm:gap-y-3 [&>dt:not(:first-child)]:mt-2 sm:[&>dt:not(:first-child)]:mt-0"
                        >
                            <dt class="text-muted-foreground">Image</dt>
                            <dd class="min-w-0">
                                <code class="font-mono text-xs break-all">{{ preview.image }}</code>
                                <span v-if="preview.images" class="text-muted-foreground">
                                    + {{ preview.images }} alternative{{ preview.images === 1 ? '' : 's' }}
                                </span>
                            </dd>
                            <dt class="text-muted-foreground">Variables</dt>
                            <dd class="tabular-nums">
                                {{ preview.variables }}
                                <span class="text-muted-foreground">· {{ preview.editable }} customers can change</span>
                            </dd>
                            <dt class="text-muted-foreground">Order options</dt>
                            <dd>
                                <span v-if="!preview.order_options.length" class="text-muted-foreground">None</span>
                                <ul v-else class="grid gap-1">
                                    <li v-for="option in preview.order_options" :key="option.label">
                                        {{ option.label }}
                                        <span class="text-muted-foreground tabular-nums">
                                            · {{ option.choices }} choices ·
                                            {{ option.required ? 'every product' : 'optional per product' }}
                                        </span>
                                    </li>
                                </ul>
                            </dd>
                        </dl>
                    </div>

                    <p v-if="preview.existing" class="flex gap-2.5 text-sm">
                        <Info class="mt-0.5 size-4 shrink-0 text-info" />
                        <span>
                            Updates <strong class="font-medium">{{ preview.existing.name }}</strong>, used by
                            {{ preview.existing.products_count }}
                            {{ preview.existing.products_count === 1 ? 'product' : 'products' }}. Existing servers keep
                            their settings; new servers get this version.
                        </span>
                    </p>
                    <p v-else class="flex gap-2.5 text-sm">
                        <Info class="mt-0.5 size-4 shrink-0 text-info" />
                        <span>Creates a new template. Products can use it once it's imported.</span>
                    </p>

                    <div v-if="preview.orphaned_options.length" class="flex gap-2.5 text-sm">
                        <TriangleAlert class="mt-0.5 size-4 shrink-0 text-warning" />
                        <div>
                            <p>These product options set a variable this file doesn't have, so they'll stop working:</p>
                            <ul class="mt-1 list-disc pl-4 text-muted-foreground">
                                <li v-for="option in preview.orphaned_options" :key="option">{{ option }}</li>
                            </ul>
                        </div>
                    </div>

                    <p v-if="preview.run_as_root || preview.capabilities.length" class="flex gap-2.5 text-sm">
                        <ShieldAlert class="mt-0.5 size-4 shrink-0 text-warning" />
                        <span>
                            {{ preview.run_as_root ? 'Starts the container as root' : 'Runs unprivileged'
                            }}{{
                                preview.capabilities.length
                                    ? ` with extra capabilities: ${preview.capabilities.join(', ')}`
                                    : ''
                            }}. Check the template's notes for why.
                        </span>
                    </p>
                </div>

                <DialogFooter>
                    <Button variant="outline" :disabled="importing" @click="preview = null">
                        <ArrowLeft /> Back
                    </Button>
                    <Button :disabled="importing" @click="confirm">
                        <LoaderCircle v-if="importing" class="animate-spin" />
                        {{ preview.existing ? 'Update template' : 'Import template' }}
                    </Button>
                </DialogFooter>
            </template>
            <template v-else>
                <Tabs v-model="source" class="gap-4">
                    <TabsList class="grid w-full grid-cols-3">
                        <TabsTrigger value="file">Upload file</TabsTrigger>
                        <TabsTrigger value="paste">Paste JSON</TabsTrigger>
                        <TabsTrigger value="url">From a link</TabsTrigger>
                    </TabsList>

                    <TabsContent value="file">
                        <label
                            :class="
                                cn(
                                    'flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border border-dashed px-6 py-10 text-center transition-colors hover:bg-muted/50 focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50',
                                    dragging && 'border-primary bg-muted/50',
                                )
                            "
                            @dragover.prevent="dragging = true"
                            @dragleave="dragging = false"
                            @drop.prevent="onDrop"
                        >
                            <component :is="fileName ? FileJson : Upload" class="size-6 text-muted-foreground" />
                            <span v-if="fileName" class="text-sm font-medium">{{ fileName }}</span>
                            <span v-else class="text-sm font-medium">Choose a .json file or drop it here</span>
                            <span class="text-xs text-muted-foreground">
                                {{
                                    fileText !== null
                                        ? `${formatSize(fileSize)} · choose another to replace it`
                                        : 'Up to 256 KB'
                                }}
                            </span>
                            <input
                                type="file"
                                accept=".json,application/json"
                                class="sr-only"
                                @change="readFile(($event.target as HTMLInputElement).files?.[0])"
                            />
                        </label>
                    </TabsContent>

                    <TabsContent value="paste">
                        <Label for="template-json" class="sr-only">Template JSON</Label>
                        <Textarea
                            id="template-json"
                            v-model="pasted"
                            spellcheck="false"
                            class="h-56 resize-none font-mono text-xs"
                            placeholder='{ "format": "ctrlpanel-template/1", "slug": "my-game", … }'
                        />
                    </TabsContent>

                    <TabsContent value="url" class="grid gap-2">
                        <Label for="template-url">Link to the file</Label>
                        <Input
                            id="template-url"
                            v-model="url"
                            type="url"
                            inputmode="url"
                            placeholder="https://raw.githubusercontent.com/…/valheim.json"
                            @keydown.enter.prevent="ready && check()"
                        />
                        <p class="text-xs text-muted-foreground">
                            HTTPS only, up to 256 KB. Use the raw file, not a page about it.
                        </p>
                    </TabsContent>
                </Tabs>

                <div
                    v-if="problems.length"
                    role="alert"
                    class="rounded-lg border border-destructive/40 bg-destructive/5 px-4 py-3 text-sm"
                >
                    <p class="flex items-center gap-2 font-medium text-destructive">
                        <TriangleAlert class="size-4" />
                        {{ heading }}
                    </p>
                    <ul class="mt-2 grid max-h-48 gap-1.5 overflow-y-auto">
                        <li v-for="([path, message], index) in problems" :key="index" class="text-muted-foreground">
                            <code v-if="!isGeneral(path)" class="mr-1.5 font-mono text-xs text-foreground">{{
                                path
                            }}</code>
                            <template v-for="(part, partIndex) in segments(message)" :key="partIndex">
                                <code v-if="partIndex % 2" class="font-mono text-xs text-foreground">{{ part }}</code>
                                <template v-else>{{ part }}</template>
                            </template>
                        </li>
                    </ul>
                </div>

                <DialogFooter>
                    <Button variant="outline" @click="open = false">Cancel</Button>
                    <Button :disabled="!ready || http.processing" @click="check">
                        <LoaderCircle v-if="http.processing" class="animate-spin" />
                        Check template
                    </Button>
                </DialogFooter>
            </template>
        </DialogContent>
    </Dialog>
</template>
