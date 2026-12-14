<script setup lang="ts">
import { router, usePoll } from '@inertiajs/vue3';
import { Archive, Download, History, LoaderCircle, MoreHorizontal, Plus, Trash2 } from '@lucide/vue';
import { computed, ref, watch } from 'vue';
import { toast } from 'vue-sonner';

import ConfirmDialog from '@/components/ConfirmDialog.vue';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { formatDateTime, formatRelative } from '@/lib/dates';
import { formatBytes } from '@/lib/files';
import { sendJson } from '@/lib/http';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

type BackupStatus = 'pending' | 'completed' | 'failed';

interface Restore {
    status: 'restoring' | 'restored' | 'failed';
    error: string | null;
    restarts_server: boolean;
    started_at: string | null;
    finished_at: string | null;
}

interface BackupRow {
    uuid: string;
    name: string;
    status: BackupStatus;
    size_bytes: number;
    error: string | null;
    created_at: string;
    completed_at: string | null;
    restore: Restore | null;
}

const props = defineProps<{ server: ServerSummary; backups: BackupRow[]; backup_limit: number }>();

const base = computed(() => `/servers/${props.server.uuid}/backups`);
const used = computed(() => props.backups.filter((backup) => backup.status !== 'failed').length);
const atLimit = computed(() => used.value >= props.backup_limit);
const pending = computed(() => props.backups.some((backup) => backup.status === 'pending'));
const restoring = computed(() => props.backups.find((backup) => backup.restore?.status === 'restoring') ?? null);
const working = computed(() => pending.value || restoring.value !== null);

const creating = ref(false);
const createOpen = ref(false);
const name = ref('');
const ignored = ref('');
const busy = ref<string | null>(null);
const confirming = ref<{ action: 'restore' | 'delete'; backup: BackupRow } | null>(null);
const confirmOpen = ref(false);

const { start, stop } = usePoll(2000, { only: ['backups'] }, { autoStart: false });

watch(
    working,
    (isWorking) => {
        if (isWorking) {
            start();
        } else {
            stop();
        }
    },
    { immediate: true },
);

watch(
    () => props.backups,
    (now, before) => {
        for (const backup of now) {
            const previous = before?.find((candidate) => candidate.uuid === backup.uuid);

            if (previous?.status === 'pending' && backup.status === 'completed') {
                toast.success(`${backup.name} is ready.`);
            } else if (previous?.status === 'pending' && backup.status === 'failed') {
                toast.error(`${backup.name} failed. ${backup.error ?? ''}`.trim());
            }

            if (previous?.restore?.status === 'restoring' && backup.restore?.status === 'restored') {
                toast.success(
                    backup.restore.restarts_server
                        ? `Restored ${backup.name}. The server is starting again.`
                        : `Restored ${backup.name}.`,
                );
            } else if (previous?.restore?.status === 'restoring' && backup.restore?.status === 'failed') {
                toast.error(`Restoring ${backup.name} failed. ${backup.restore.error ?? ''}`.trim());
            }
        }
    },
);

const confirmText = computed(() => {
    const target = confirming.value;

    if (!target) {
        return { title: '', description: '', label: '' };
    }

    if (target.action === 'restore') {
        return {
            title: `Restore ${target.backup.name}?`,
            description: `The server is stopped and all of its files are replaced with this backup from ${formatDateTime(target.backup.created_at)}. Changes made since then are lost. If the server is running, it starts again by itself once the restore is done.`,
            label: 'Stop and restore',
        };
    }

    return {
        title: `Delete ${target.backup.name}?`,
        description: 'The backup is deleted for good and its slot becomes free.',
        label: 'Delete',
    };
});

function reload() {
    router.reload({ only: ['backups'] });
}

function openCreate() {
    name.value = '';
    ignored.value = '';
    createOpen.value = true;
}

async function create() {
    creating.value = true;

    try {
        await sendJson('POST', base.value, {
            name: name.value.trim() || null,
            ignored: ignored.value
                .split(/[\n,]/)
                .map((pattern) => pattern.trim())
                .filter((pattern) => pattern !== ''),
        });
        createOpen.value = false;
        toast.info('Backup started. It’s ready in a minute or two.');
        reload();
    } catch (error) {
        toast.error((error as Error).message);
    } finally {
        creating.value = false;
    }
}

function ask(action: 'restore' | 'delete', backup: BackupRow) {
    confirming.value = { action, backup };
    confirmOpen.value = true;
}

async function confirm() {
    const target = confirming.value;
    if (!target) {
        return;
    }

    busy.value = target.backup.uuid;

    try {
        if (target.action === 'restore') {
            await sendJson('POST', `${base.value}/${target.backup.uuid}/restorations`, {});
            toast.info(`Restoring ${target.backup.name}. The server stops while its files are replaced.`);
            reload();
        } else {
            await sendJson('DELETE', `${base.value}/${target.backup.uuid}`, {});
            toast.success(`Deleted ${target.backup.name}.`);
            reload();
        }
    } catch (error) {
        toast.error((error as Error).message);
    } finally {
        busy.value = null;
    }
}

function when(value: string): string {
    return Date.now() - new Date(value).getTime() < 86_400_000 ? formatRelative(value) : formatDateTime(value);
}
</script>

<template>
    <div class="flex flex-col gap-4">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
                <p class="text-sm">
                    <span class="font-semibold tabular-nums">{{ used }} of {{ backup_limit }}</span>
                    <span class="text-muted-foreground"> backup {{ backup_limit === 1 ? 'slot' : 'slots' }} used</span>
                </p>
                <p class="mt-0.5 text-xs text-muted-foreground">
                    <template v-if="backup_limit === 0">Your plan doesn’t include backups.</template>
                    <template v-else-if="atLimit">All slots are in use. Delete a backup to make a new one.</template>
                    <template v-else
                        >Backups are kept outside the server’s files and don’t count toward its disk.</template
                    >
                </p>
            </div>
            <Button
                size="sm"
                :disabled="atLimit || creating || restoring !== null"
                class="self-start sm:self-auto"
                @click="openCreate"
            >
                <Plus /> Create backup
            </Button>
        </div>

        <div
            v-if="restoring"
            class="flex items-start gap-3 rounded-lg border border-info/30 bg-info/10 px-4 py-3 text-sm"
            role="status"
        >
            <LoaderCircle class="mt-0.5 size-4 shrink-0 animate-spin text-info" aria-hidden="true" />
            <div>
                <p class="font-medium">Restoring {{ restoring.name }}</p>
                <p class="mt-0.5 text-muted-foreground">
                    The server is stopped and its files are locked while they’re replaced. Power actions, file changes,
                    and other backups wait until it’s done{{
                        restoring.restore?.restarts_server ? ', then the server starts again by itself' : ''
                    }}.
                </p>
            </div>
        </div>

        <div
            v-if="backups.length === 0"
            class="flex flex-col items-center gap-2 rounded-lg border border-dashed px-6 py-14 text-center"
        >
            <Archive class="size-7 text-muted-foreground" aria-hidden="true" />
            <p class="font-medium">No backups yet</p>
            <p class="max-w-sm text-sm text-muted-foreground">
                Make one before big changes, like a version update or new plugins, so you can roll back.
            </p>
        </div>

        <ul v-else class="divide-y overflow-hidden rounded-lg border bg-card">
            <li
                v-for="backup in backups"
                :key="backup.uuid"
                class="flex items-center gap-3 px-4 py-3 transition-colors hover:bg-muted/30"
            >
                <div
                    class="flex size-9 shrink-0 items-center justify-center rounded-md border"
                    :class="{
                        'border-destructive/30 bg-destructive/10 text-destructive': backup.status === 'failed',
                        'bg-muted/40 text-muted-foreground': backup.status !== 'failed',
                    }"
                >
                    <LoaderCircle
                        v-if="backup.status === 'pending' || backup.restore?.status === 'restoring'"
                        class="size-4 animate-spin"
                        aria-hidden="true"
                    />
                    <Archive v-else class="size-4" aria-hidden="true" />
                </div>
                <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                        <p class="truncate font-medium">{{ backup.name }}</p>
                        <span
                            v-if="backup.status !== 'completed'"
                            class="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-medium"
                            :class="
                                backup.status === 'pending'
                                    ? 'border-info/30 bg-info/10 text-info'
                                    : 'border-destructive/30 bg-destructive/10 text-destructive'
                            "
                        >
                            <span
                                class="size-1.5 rounded-full"
                                :class="backup.status === 'pending' ? 'animate-pulse bg-info' : 'bg-destructive'"
                                aria-hidden="true"
                            />
                            {{ backup.status === 'pending' ? 'In progress' : 'Failed' }}
                        </span>
                        <span
                            v-if="backup.restore?.status === 'restoring'"
                            class="inline-flex items-center gap-1.5 rounded-full border border-info/30 bg-info/10 px-2 py-0.5 text-xs font-medium text-info"
                        >
                            <span class="size-1.5 animate-pulse rounded-full bg-info" aria-hidden="true" /> Restoring
                        </span>
                        <span
                            v-else-if="backup.restore?.status === 'failed'"
                            class="inline-flex items-center gap-1.5 rounded-full border border-destructive/30 bg-destructive/10 px-2 py-0.5 text-xs font-medium text-destructive"
                        >
                            <span class="size-1.5 rounded-full bg-destructive" aria-hidden="true" /> Restore failed
                        </span>
                    </div>
                    <p class="mt-0.5 text-xs text-muted-foreground tabular-nums">
                        <span :title="formatDateTime(backup.created_at)">{{ when(backup.created_at) }}</span>
                        <template v-if="backup.status === 'completed'">
                            · {{ formatBytes(backup.size_bytes) }}</template
                        >
                        <template v-else-if="backup.status === 'failed'"> · doesn’t use a slot</template>
                        <template v-if="backup.restore?.status === 'restored' && backup.restore.finished_at">
                            · restored {{ when(backup.restore.finished_at) }}</template
                        >
                    </p>
                    <p v-if="backup.status === 'failed' && backup.error" class="mt-1 text-xs text-destructive">
                        {{ backup.error }}
                    </p>
                    <p
                        v-if="backup.restore?.status === 'failed' && backup.restore.error"
                        class="mt-1 text-xs text-destructive"
                    >
                        {{ backup.restore.error }}
                    </p>
                </div>
                <Button
                    v-if="backup.status === 'completed'"
                    variant="outline"
                    size="sm"
                    as-child
                    class="hidden sm:inline-flex"
                >
                    <a :href="`${base}/${backup.uuid}/downloads`" download><Download /> Download</a>
                </Button>
                <DropdownMenu>
                    <DropdownMenuTrigger as-child>
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            class="text-muted-foreground"
                            :disabled="busy === backup.uuid"
                            :aria-label="`Actions for ${backup.name}`"
                        >
                            <LoaderCircle v-if="busy === backup.uuid" class="animate-spin" />
                            <MoreHorizontal v-else />
                        </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" class="w-44">
                        <DropdownMenuItem v-if="backup.status === 'completed'" as-child>
                            <a :href="`${base}/${backup.uuid}/downloads`" download><Download /> Download</a>
                        </DropdownMenuItem>
                        <DropdownMenuItem
                            v-if="backup.status === 'completed'"
                            :disabled="restoring !== null"
                            @select="ask('restore', backup)"
                        >
                            <History /> Restore
                        </DropdownMenuItem>
                        <DropdownMenuSeparator v-if="backup.status === 'completed'" />
                        <DropdownMenuItem
                            variant="destructive"
                            :disabled="backup.status === 'pending' || backup.restore?.status === 'restoring'"
                            @select="ask('delete', backup)"
                        >
                            <Trash2 /> Delete
                        </DropdownMenuItem>
                    </DropdownMenuContent>
                </DropdownMenu>
            </li>
        </ul>

        <Dialog v-model:open="createOpen">
            <DialogContent class="sm:max-w-md">
                <form class="grid gap-5" @submit.prevent="create">
                    <DialogHeader>
                        <DialogTitle>Create backup</DialogTitle>
                        <DialogDescription>
                            Archives all of the server’s files. The server keeps running while the backup is made.
                        </DialogDescription>
                    </DialogHeader>
                    <div class="grid content-start gap-2">
                        <Label for="backup-name"
                            >Name <span class="font-normal text-muted-foreground">(optional)</span></Label
                        >
                        <Input id="backup-name" v-model="name" maxlength="100" placeholder="Before updating to 1.21" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="backup-ignored">
                            Leave out <span class="font-normal text-muted-foreground">(optional)</span>
                        </Label>
                        <Textarea
                            id="backup-ignored"
                            v-model="ignored"
                            rows="3"
                            class="font-mono text-xs"
                            placeholder="logs&#10;cache&#10;*.jar"
                        />
                        <p class="text-xs text-muted-foreground">
                            One folder, file, or *.extension per line. Restoring this backup removes them.
                        </p>
                    </div>
                    <DialogFooter>
                        <DialogClose as-child><Button type="button" variant="outline">Cancel</Button></DialogClose>
                        <Button type="submit" :disabled="creating">
                            <LoaderCircle v-if="creating" class="animate-spin" /> Create backup
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>

        <ConfirmDialog
            v-model:open="confirmOpen"
            :title="confirmText.title"
            :description="confirmText.description"
            :confirm-label="confirmText.label"
            @confirm="confirm"
        />
    </div>
</template>
