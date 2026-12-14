<script setup lang="ts">
import { Link, router, usePoll } from '@inertiajs/vue3';
import {
    ArrowDown,
    ArrowLeft,
    ArrowUp,
    ChevronRight,
    ChevronsUpDown,
    CircleAlert,
    Download,
    FileArchive,
    FilePen,
    FilePlus,
    FolderOpen,
    FolderPlus,
    FolderUp,
    House,
    LoaderCircle,
    MoreHorizontal,
    PackageOpen,
    Pencil,
    Search,
    Trash2,
    Upload,
    X,
} from '@lucide/vue';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { toast } from 'vue-sonner';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import NameDialog from '@/components/files/NameDialog.vue';
import UploadQueue from '@/components/files/UploadQueue.vue';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { formatDateTime, formatRelative } from '@/lib/dates';
import {
    downloadUrl,
    editorUrl,
    entryIcon,
    type FileEntry,
    folderUrl,
    formatBytes,
    isArchive,
    isEditable,
    joinPath,
    parentOf,
    type QueuedUpload,
} from '@/lib/files';
import { sendJson, uploadForm } from '@/lib/http';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

type SortKey = 'name' | 'size' | 'modified';
type Dialog = { kind: 'file' } | { kind: 'folder' } | { kind: 'rename'; entry: FileEntry };

const props = defineProps<{
    server: ServerSummary;
    directory: string;
    entries: FileEntry[];
    problem: string | null;
    restoring: boolean;
    disk: { used_bytes: number; limit_bytes: number };
    limits: { editor_bytes: number; upload_bytes: number };
}>();

const base = computed(() => `/servers/${props.server.uuid}/files`);
const locked = computed(() => props.problem !== null || props.restoring);

const restorePoll = usePoll(3000, { only: ['entries', 'disk', 'problem', 'restoring'] }, { autoStart: false });

watch(
    () => props.restoring,
    (restoring) => (restoring ? restorePoll.start() : restorePoll.stop()),
    { immediate: true },
);

const query = ref('');
const sort = ref<{ key: SortKey; direction: 'asc' | 'desc' }>({ key: 'name', direction: 'asc' });
const selected = ref<Set<string>>(new Set());
const busy = ref(false);
const dialog = ref<Dialog | null>(null);
const nameDialogOpen = ref(false);
const confirmingDelete = ref<string[] | null>(null);
const deleteDialogOpen = ref(false);
const uploads = ref<QueuedUpload[]>([]);
const dragDepth = ref(0);
const picker = ref<HTMLInputElement | null>(null);
let nextUploadId = 0;

const crumbs = computed(() => {
    const parts = props.directory === '' ? [] : props.directory.split('/');

    return parts.map((name, index) => ({ name, path: parts.slice(0, index + 1).join('/') }));
});

const visible = computed(() => {
    const needle = query.value.trim().toLowerCase();
    const factor = sort.value.direction === 'asc' ? 1 : -1;
    const rows =
        needle === '' ? props.entries : props.entries.filter((entry) => entry.name.toLowerCase().includes(needle));

    return [...rows].sort((a, b) => {
        const folders = Number(b.kind === 'directory') - Number(a.kind === 'directory');
        if (folders !== 0) {
            return folders;
        }

        const byName = a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' });
        if (sort.value.key === 'size') {
            return (a.size - b.size) * factor || byName;
        }
        if (sort.value.key === 'modified') {
            return ((a.modified_at ?? '').localeCompare(b.modified_at ?? '') || byName) * factor;
        }

        return byName * factor;
    });
});

const summary = computed(() => {
    const folders = props.entries.filter((entry) => entry.kind === 'directory').length;
    const files = props.entries.length - folders;

    return [plural(folders, 'folder'), plural(files, 'file')].join(' · ');
});

const selection = computed(() => props.entries.filter((entry) => selected.value.has(entry.path)));
const allSelected = computed<boolean | 'indeterminate'>(() => {
    if (selected.value.size === 0) {
        return false;
    }

    return visible.value.every((entry) => selected.value.has(entry.path)) ? true : 'indeterminate';
});

const diskShare = computed(() =>
    props.disk.limit_bytes > 0 ? Math.min(100, (props.disk.used_bytes / props.disk.limit_bytes) * 100) : 0,
);
const remainingBytes = computed(() => Math.max(0, props.disk.limit_bytes - props.disk.used_bytes));
const uploading = computed(() =>
    uploads.value.some((upload) => upload.status === 'uploading' || upload.status === 'queued'),
);

const dialogText = computed(() => {
    const where = props.directory === '' ? 'the server’s main folder' : `/${props.directory}`;

    switch (dialog.value?.kind) {
        case 'folder':
            return {
                title: 'New folder',
                description: `Creates a folder in ${where}. Use slashes to create nested folders.`,
                label: 'Folder name',
                submit: 'Create folder',
                initial: '',
            };
        case 'rename':
            return {
                title: `Rename ${dialog.value.entry.name}`,
                description: 'Use slashes to move it into another folder, like plugins/old.jar.',
                label: 'New name',
                submit: 'Rename',
                initial: dialog.value.entry.name,
            };
        default:
            return {
                title: 'New file',
                description: `Creates an empty file in ${where} and opens it in the editor.`,
                label: 'File name',
                submit: 'Create and edit',
                initial: '',
            };
    }
});

watch(
    () => props.directory,
    () => {
        selected.value = new Set();
        query.value = '';
    },
);

watch(
    () => props.entries,
    (entries) => {
        const paths = new Set(entries.map((entry) => entry.path));
        selected.value = new Set([...selected.value].filter((path) => paths.has(path)));
    },
);

function plural(count: number, noun: string): string {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

function toggleSort(key: SortKey) {
    sort.value =
        sort.value.key === key
            ? { key, direction: sort.value.direction === 'asc' ? 'desc' : 'asc' }
            : { key, direction: key === 'name' ? 'asc' : 'desc' };
}

function ariaSort(key: SortKey) {
    if (sort.value.key !== key) {
        return 'none';
    }

    return sort.value.direction === 'asc' ? 'ascending' : 'descending';
}

function toggle(entry: FileEntry, checked: boolean | 'indeterminate') {
    const next = new Set(selected.value);
    if (checked === true) {
        next.add(entry.path);
    } else {
        next.delete(entry.path);
    }
    selected.value = next;
}

function toggleAll(checked: boolean | 'indeterminate') {
    selected.value = checked === true ? new Set(visible.value.map((entry) => entry.path)) : new Set();
}

function reload() {
    router.reload({ only: ['entries', 'disk', 'problem', 'restoring'] });
}

async function run(action: () => Promise<unknown>, success?: string) {
    busy.value = true;

    try {
        await action();
        if (success) {
            toast.success(success);
        }
        reload();
        return true;
    } catch (error) {
        toast.error((error as Error).message);
        return false;
    } finally {
        busy.value = false;
    }
}

function openDialog(next: Dialog) {
    dialog.value = next;
    nameDialogOpen.value = true;
}

async function submitName(name: string) {
    const current = dialog.value;
    if (!current) {
        return;
    }

    if (current.kind === 'file') {
        const path = joinPath(props.directory, name);
        const created = await run(() => sendJson('POST', base.value, { path }));
        if (created) {
            nameDialogOpen.value = false;
            router.visit(editorUrl(props.server.uuid, path));
        }
        return;
    }

    if (current.kind === 'folder') {
        const done = await run(
            () => sendJson('POST', `${base.value}/directories`, { path: joinPath(props.directory, name) }),
            `Created ${name}.`,
        );
        nameDialogOpen.value = !done;
        return;
    }

    const done = await run(
        () =>
            sendJson('POST', `${base.value}/moves`, { from: current.entry.path, to: joinPath(props.directory, name) }),
        `Renamed ${current.entry.name} to ${name}.`,
    );
    nameDialogOpen.value = !done;
}

function askDelete(paths: string[]) {
    confirmingDelete.value = paths;
    deleteDialogOpen.value = true;
}

const deleteText = computed(() => {
    const paths = confirmingDelete.value ?? [];
    const entry = paths.length === 1 ? props.entries.find((candidate) => candidate.path === paths[0]) : undefined;

    if (entry) {
        return {
            title: `Delete ${entry.name}?`,
            description:
                entry.kind === 'directory'
                    ? 'The folder and everything in it are deleted for good. Make a backup first if you might need them.'
                    : 'The file is deleted for good. Make a backup first if you might need it.',
        };
    }

    return {
        title: `Delete ${plural(paths.length, 'item')}?`,
        description: 'The selected files and folders are deleted for good. Make a backup first if you might need them.',
    };
});

async function destroy() {
    const paths = confirmingDelete.value ?? [];
    const label = paths.length === 1 ? (paths[0].split('/').pop() ?? '') : plural(paths.length, 'item');

    const done = await run(() => sendJson('DELETE', base.value, { paths }), `Deleted ${label}.`);
    if (done) {
        selected.value = new Set();
    }
}

async function compress(entries: FileEntry[]) {
    busy.value = true;
    const pending = toast.loading(
        `Compressing ${entries.length === 1 ? entries[0].name : plural(entries.length, 'item')}…`,
    );

    try {
        const archive = await sendJson<{ path: string }>('POST', `${base.value}/archives`, {
            directory: props.directory,
            names: entries.map((entry) => entry.name),
        });
        toast.success(`Created ${archive.path.split('/').pop()}.`, { id: pending });
        selected.value = new Set();
        reload();
    } catch (error) {
        toast.error((error as Error).message, { id: pending });
    } finally {
        busy.value = false;
    }
}

async function extract(entry: FileEntry) {
    busy.value = true;
    const pending = toast.loading(`Extracting ${entry.name}…`);

    try {
        await sendJson('POST', `${base.value}/extractions`, { path: entry.path });
        toast.success(`Extracted ${entry.name}.`, { id: pending });
        reload();
    } catch (error) {
        toast.error((error as Error).message, { id: pending });
    } finally {
        busy.value = false;
    }
}

function enqueue(files: File[]) {
    if (props.problem || props.restoring) {
        return;
    }

    let room = remainingBytes.value;
    const added = files.map((file): QueuedUpload => {
        const tooLarge = file.size > props.limits.upload_bytes;
        const noRoom = !tooLarge && file.size > room;
        room -= tooLarge || noRoom ? 0 : file.size;

        return {
            id: nextUploadId++,
            file,
            directory: props.directory,
            progress: 0,
            status: tooLarge || noRoom ? 'failed' : 'queued',
            error: tooLarge
                ? `Larger than the ${formatBytes(props.limits.upload_bytes)} upload limit.`
                : noRoom
                  ? 'Not enough disk space left.'
                  : null,
        };
    });

    uploads.value = [...uploads.value, ...added];
    void drain();
}

let draining = false;

async function drain() {
    if (draining) {
        return;
    }
    draining = true;

    let uploaded = 0;
    let next: QueuedUpload | undefined;

    while ((next = uploads.value.find((upload) => upload.status === 'queued'))) {
        const upload = next;
        upload.status = 'uploading';

        const form = new FormData();
        form.append('directory', upload.directory);
        form.append('files[]', upload.file, upload.file.name);

        try {
            await uploadForm(`${base.value}/uploads`, form, (share) => {
                upload.progress = Math.round(share * 100);
            });
            upload.progress = 100;
            upload.status = 'done';
            uploaded += 1;
        } catch (error) {
            upload.status = 'failed';
            upload.error = (error as Error).message;
        }
    }

    draining = false;

    if (uploaded > 0) {
        toast.success(`Uploaded ${plural(uploaded, 'file')}.`);
        reload();
    }

    setTimeout(() => {
        uploads.value = uploads.value.filter((upload) => upload.status !== 'done');
    }, 2500);
}

function pickFiles(event: Event) {
    const input = event.target as HTMLInputElement;
    enqueue(Array.from(input.files ?? []));
    input.value = '';
}

function hasFiles(event: DragEvent) {
    return Array.from(event.dataTransfer?.types ?? []).includes('Files');
}

function dragEnter(event: DragEvent) {
    if (hasFiles(event)) {
        dragDepth.value += 1;
    }
}

function dragLeave(event: DragEvent) {
    if (hasFiles(event)) {
        dragDepth.value = Math.max(0, dragDepth.value - 1);
    }
}

function drop(event: DragEvent) {
    dragDepth.value = 0;

    const items = Array.from(event.dataTransfer?.items ?? []);
    const folders = items.filter((item) => item.webkitGetAsEntry?.()?.isDirectory).length;
    const files = items
        .filter((item) => item.kind === 'file' && !item.webkitGetAsEntry?.()?.isDirectory)
        .map((item) => item.getAsFile())
        .filter((file): file is File => file !== null);

    if (folders > 0) {
        toast.info('Folders can’t be uploaded directly. Zip them, upload the archive, then extract it here.');
    }

    enqueue(files);
}

function warnBeforeLeaving(event: BeforeUnloadEvent) {
    if (uploading.value) {
        event.preventDefault();
    }
}

onMounted(() => window.addEventListener('beforeunload', warnBeforeLeaving));
onBeforeUnmount(() => window.removeEventListener('beforeunload', warnBeforeLeaving));

function modified(entry: FileEntry): string {
    if (!entry.modified_at) {
        return '—';
    }

    const age = Date.now() - new Date(entry.modified_at).getTime();

    return age < 86_400_000 ? formatRelative(entry.modified_at) : formatDateTime(entry.modified_at);
}
</script>

<template>
    <div
        class="relative flex flex-col gap-4"
        @dragenter.prevent="dragEnter"
        @dragover.prevent
        @dragleave.prevent="dragLeave"
        @drop.prevent="drop"
    >
        <div class="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
            <nav aria-label="Folder" class="flex min-w-0 items-center gap-1 text-sm">
                <Button
                    v-if="directory !== ''"
                    variant="ghost"
                    size="icon-sm"
                    as-child
                    class="-ml-2 shrink-0 text-muted-foreground"
                >
                    <Link :href="folderUrl(server.uuid, parentOf(directory))" aria-label="Up one folder">
                        <ArrowLeft />
                    </Link>
                </Button>
                <ol class="flex min-w-0 flex-wrap items-center gap-0.5 font-mono">
                    <li class="flex items-center">
                        <Link
                            :href="folderUrl(server.uuid, '')"
                            class="inline-flex items-center gap-1.5 rounded px-1.5 py-1 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
                            :aria-current="directory === '' ? 'page' : undefined"
                        >
                            <House class="size-3.5" aria-hidden="true" />
                            <span class="font-sans">Files</span>
                        </Link>
                    </li>
                    <li v-for="(crumb, index) in crumbs" :key="crumb.path" class="flex min-w-0 items-center">
                        <ChevronRight class="size-3.5 shrink-0 text-muted-foreground/60" aria-hidden="true" />
                        <span
                            v-if="index === crumbs.length - 1"
                            class="truncate px-1.5 py-1 font-medium text-foreground"
                            aria-current="page"
                        >
                            {{ crumb.name }}
                        </span>
                        <Link
                            v-else
                            :href="folderUrl(server.uuid, crumb.path)"
                            class="truncate rounded px-1.5 py-1 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
                        >
                            {{ crumb.name }}
                        </Link>
                    </li>
                </ol>
            </nav>

            <div class="flex flex-wrap items-center gap-2">
                <Button variant="outline" size="sm" :disabled="locked" @click="openDialog({ kind: 'file' })">
                    <FilePlus /> New file
                </Button>
                <Button variant="outline" size="sm" :disabled="locked" @click="openDialog({ kind: 'folder' })">
                    <FolderPlus /> New folder
                </Button>
                <Button size="sm" :disabled="locked" @click="picker?.click()"><Upload /> Upload</Button>
                <input ref="picker" type="file" multiple class="hidden" @change="pickFiles" />
            </div>
        </div>

        <div
            v-if="restoring"
            class="flex items-start gap-3 rounded-lg border border-info/30 bg-info/10 px-4 py-3 text-sm"
            role="status"
        >
            <LoaderCircle class="mt-0.5 size-4 shrink-0 animate-spin text-info" aria-hidden="true" />
            <p>
                <span class="font-medium">A backup is being restored.</span>
                <span class="text-muted-foreground">
                    Files can be viewed and downloaded, but not changed, until the
                    <Link
                        :href="`/servers/${server.uuid}/backups`"
                        class="underline underline-offset-2 hover:text-foreground"
                        >restore</Link
                    >
                    is done.
                </span>
            </p>
        </div>

        <UploadQueue
            v-if="uploads.length > 0"
            :uploads="uploads"
            @dismiss="uploads = uploads.filter((u) => u.id !== $event)"
        />

        <div class="relative overflow-hidden rounded-lg border bg-card">
            <div class="flex min-h-12 flex-wrap items-center gap-2 border-b px-3 py-2">
                <template v-if="selection.length > 0">
                    <p class="text-sm font-medium tabular-nums">{{ selection.length }} selected</p>
                    <div class="ml-auto flex flex-wrap items-center gap-1.5">
                        <Button variant="outline" size="sm" :disabled="busy || restoring" @click="compress(selection)">
                            <FileArchive /> Compress
                        </Button>
                        <Button
                            variant="outline"
                            size="sm"
                            class="text-destructive hover:border-destructive/40 hover:bg-destructive/10 hover:text-destructive"
                            :disabled="busy || restoring"
                            @click="askDelete(selection.map((entry) => entry.path))"
                        >
                            <Trash2 /> Delete
                        </Button>
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label="Clear selection"
                            @click="selected = new Set()"
                        >
                            <X />
                        </Button>
                    </div>
                </template>
                <template v-else>
                    <div class="relative w-full sm:w-64">
                        <Search
                            class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                            aria-hidden="true"
                        />
                        <Input
                            v-model="query"
                            type="search"
                            placeholder="Filter this folder"
                            aria-label="Filter this folder"
                            class="h-8 pl-8"
                        />
                    </div>
                    <p class="ml-auto hidden text-sm text-muted-foreground tabular-nums sm:block">{{ summary }}</p>
                </template>
            </div>

            <div v-if="problem" class="flex flex-col items-center gap-3 px-6 py-14 text-center">
                <CircleAlert class="size-7 text-muted-foreground" aria-hidden="true" />
                <p class="font-medium">{{ problem }}</p>
                <Button v-if="directory !== ''" variant="outline" size="sm" as-child>
                    <Link :href="folderUrl(server.uuid, '')">Back to the main folder</Link>
                </Button>
            </div>

            <div v-else-if="entries.length === 0" class="flex flex-col items-center gap-2 px-6 py-14 text-center">
                <FolderOpen class="size-7 text-muted-foreground" aria-hidden="true" />
                <p class="font-medium">This folder is empty</p>
                <p class="max-w-sm text-sm text-muted-foreground">Drop files here to upload them, or create a file.</p>
            </div>

            <table v-else class="w-full text-sm">
                <thead>
                    <tr class="border-b text-left text-xs text-muted-foreground">
                        <th class="w-10 py-2 pr-0 pl-4">
                            <Checkbox
                                :model-value="allSelected"
                                aria-label="Select all"
                                class="translate-y-0.5"
                                @update:model-value="toggleAll"
                            />
                        </th>
                        <th class="px-3 py-2 font-medium" :aria-sort="ariaSort('name')">
                            <button
                                type="button"
                                class="-mx-1.5 inline-flex h-7 items-center gap-1 rounded-md px-1.5 transition-colors hover:bg-muted hover:text-foreground"
                                :class="sort.key === 'name' && 'text-foreground'"
                                @click="toggleSort('name')"
                            >
                                Name
                                <ArrowUp v-if="sort.key === 'name' && sort.direction === 'asc'" class="size-3.5" />
                                <ArrowDown v-else-if="sort.key === 'name'" class="size-3.5" />
                                <ChevronsUpDown v-else class="size-3.5 opacity-50" />
                            </button>
                        </th>
                        <th
                            class="hidden w-28 px-3 py-2 text-right font-medium sm:table-cell"
                            :aria-sort="ariaSort('size')"
                        >
                            <button
                                type="button"
                                class="-mx-1.5 inline-flex h-7 flex-row-reverse items-center gap-1 rounded-md px-1.5 transition-colors hover:bg-muted hover:text-foreground"
                                :class="sort.key === 'size' && 'text-foreground'"
                                @click="toggleSort('size')"
                            >
                                Size
                                <ArrowUp v-if="sort.key === 'size' && sort.direction === 'asc'" class="size-3.5" />
                                <ArrowDown v-else-if="sort.key === 'size'" class="size-3.5" />
                                <ChevronsUpDown v-else class="size-3.5 opacity-50" />
                            </button>
                        </th>
                        <th class="hidden w-48 px-3 py-2 font-medium md:table-cell" :aria-sort="ariaSort('modified')">
                            <button
                                type="button"
                                class="-mx-1.5 inline-flex h-7 items-center gap-1 rounded-md px-1.5 transition-colors hover:bg-muted hover:text-foreground"
                                :class="sort.key === 'modified' && 'text-foreground'"
                                @click="toggleSort('modified')"
                            >
                                Modified
                                <ArrowUp v-if="sort.key === 'modified' && sort.direction === 'asc'" class="size-3.5" />
                                <ArrowDown v-else-if="sort.key === 'modified'" class="size-3.5" />
                                <ChevronsUpDown v-else class="size-3.5 opacity-50" />
                            </button>
                        </th>
                        <th class="w-12 py-2 pr-3"><span class="sr-only">Actions</span></th>
                    </tr>
                </thead>
                <tbody>
                    <tr
                        v-for="entry in visible"
                        :key="entry.path"
                        class="group border-b transition-colors last:border-b-0 hover:bg-muted/40"
                        :class="selected.has(entry.path) && 'bg-primary/5 hover:bg-primary/10'"
                    >
                        <td class="w-10 py-2 pr-0 pl-4">
                            <Checkbox
                                :model-value="selected.has(entry.path)"
                                :aria-label="`Select ${entry.name}`"
                                class="translate-y-0.5"
                                @update:model-value="toggle(entry, $event)"
                            />
                        </td>
                        <td class="max-w-0 px-3 py-2">
                            <div class="flex min-w-0 items-center gap-2.5">
                                <component
                                    :is="entryIcon(entry)"
                                    class="size-4 shrink-0"
                                    :class="entry.kind === 'directory' ? 'text-primary' : 'text-muted-foreground'"
                                    aria-hidden="true"
                                />
                                <div class="min-w-0">
                                    <Link
                                        v-if="entry.kind === 'directory'"
                                        :href="folderUrl(server.uuid, entry.path)"
                                        class="block truncate font-medium hover:underline"
                                    >
                                        {{ entry.name }}
                                    </Link>
                                    <Link
                                        v-else-if="isEditable(entry, limits.editor_bytes)"
                                        :href="editorUrl(server.uuid, entry.path)"
                                        class="block truncate hover:underline"
                                    >
                                        {{ entry.name }}
                                    </Link>
                                    <span v-else class="block truncate" :class="entry.kind === 'symlink' && 'italic'">
                                        {{ entry.name }}
                                    </span>
                                    <p class="text-xs text-muted-foreground tabular-nums sm:hidden">
                                        <template v-if="entry.kind === 'file'"
                                            >{{ formatBytes(entry.size) }} ·
                                        </template>
                                        {{ modified(entry) }}
                                    </p>
                                </div>
                            </div>
                        </td>
                        <td class="hidden px-3 py-2 text-right text-muted-foreground tabular-nums sm:table-cell">
                            {{ entry.kind === 'file' ? formatBytes(entry.size) : '—' }}
                        </td>
                        <td
                            class="hidden px-3 py-2 text-muted-foreground tabular-nums md:table-cell"
                            :title="entry.modified_at ? formatDateTime(entry.modified_at) : undefined"
                        >
                            {{ modified(entry) }}
                        </td>
                        <td class="py-1.5 pr-3 text-right">
                            <DropdownMenu>
                                <DropdownMenuTrigger as-child>
                                    <Button
                                        variant="ghost"
                                        size="icon-sm"
                                        class="text-muted-foreground"
                                        :aria-label="`Actions for ${entry.name}`"
                                    >
                                        <MoreHorizontal />
                                    </Button>
                                </DropdownMenuTrigger>
                                <DropdownMenuContent align="end" class="w-44">
                                    <DropdownMenuItem v-if="entry.kind === 'directory'" as-child>
                                        <Link :href="folderUrl(server.uuid, entry.path)"><FolderOpen /> Open</Link>
                                    </DropdownMenuItem>
                                    <DropdownMenuItem v-else-if="isEditable(entry, limits.editor_bytes)" as-child>
                                        <Link :href="editorUrl(server.uuid, entry.path)"><FilePen /> Edit</Link>
                                    </DropdownMenuItem>
                                    <DropdownMenuItem
                                        :disabled="restoring"
                                        @select="openDialog({ kind: 'rename', entry })"
                                    >
                                        <Pencil /> Rename
                                    </DropdownMenuItem>
                                    <DropdownMenuItem v-if="entry.kind === 'file'" as-child>
                                        <a :href="downloadUrl(server.uuid, entry.path)" download
                                            ><Download /> Download</a
                                        >
                                    </DropdownMenuItem>
                                    <DropdownMenuItem
                                        v-if="isArchive(entry.name)"
                                        :disabled="busy || restoring"
                                        @select="extract(entry)"
                                    >
                                        <PackageOpen /> Extract here
                                    </DropdownMenuItem>
                                    <DropdownMenuItem
                                        v-if="entry.kind !== 'symlink'"
                                        :disabled="busy || restoring"
                                        @select="compress([entry])"
                                    >
                                        <FileArchive /> Compress
                                    </DropdownMenuItem>
                                    <DropdownMenuSeparator />
                                    <DropdownMenuItem
                                        variant="destructive"
                                        :disabled="restoring"
                                        @select="askDelete([entry.path])"
                                    >
                                        <Trash2 /> Delete
                                    </DropdownMenuItem>
                                </DropdownMenuContent>
                            </DropdownMenu>
                        </td>
                    </tr>
                    <tr v-if="visible.length === 0">
                        <td colspan="5" class="px-6 py-10 text-center text-sm text-muted-foreground">
                            Nothing in this folder matches “{{ query }}”.
                        </td>
                    </tr>
                </tbody>
            </table>

            <div
                v-if="dragDepth > 0 && !locked"
                class="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed border-primary/60 bg-background/85 backdrop-blur-[2px]"
            >
                <FolderUp class="size-7 text-primary" aria-hidden="true" />
                <p class="font-medium">Drop to upload to /{{ directory }}</p>
                <p class="text-xs text-muted-foreground">Up to {{ formatBytes(limits.upload_bytes) }} per file</p>
            </div>
        </div>

        <div class="flex flex-col gap-2 text-xs text-muted-foreground sm:flex-row sm:items-center sm:justify-between">
            <p>
                Drag files onto the list to upload them. Text files up to {{ formatBytes(limits.editor_bytes) }} open in
                the editor.
            </p>
            <div class="flex items-center gap-2.5" :title="`${formatBytes(remainingBytes)} free`">
                <span class="tabular-nums">
                    <span class="font-semibold text-foreground">{{ formatBytes(disk.used_bytes) }}</span>
                    of {{ formatBytes(disk.limit_bytes) }} used
                </span>
                <div
                    class="h-1.5 w-24 overflow-hidden rounded-full bg-muted"
                    role="meter"
                    :aria-valuenow="Math.round(diskShare)"
                    aria-valuemin="0"
                    aria-valuemax="100"
                    aria-label="Disk usage"
                >
                    <div
                        class="h-full rounded-full transition-[width]"
                        :class="diskShare >= 100 ? 'bg-destructive' : diskShare >= 85 ? 'bg-warning' : 'bg-primary'"
                        :style="{ width: `${diskShare}%` }"
                    />
                </div>
            </div>
        </div>

        <NameDialog
            v-model:open="nameDialogOpen"
            :title="dialogText.title"
            :description="dialogText.description"
            :label="dialogText.label"
            :submit-label="dialogText.submit"
            :initial="dialogText.initial"
            :busy="busy"
            @submit="submitName"
        />
        <ConfirmDialog
            v-model:open="deleteDialogOpen"
            :title="deleteText.title"
            :description="deleteText.description"
            @confirm="destroy"
        />
    </div>
</template>
