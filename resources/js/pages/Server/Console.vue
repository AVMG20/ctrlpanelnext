<script setup lang="ts">
import { ArrowDown, Play, RotateCw, Skull, Square } from '@lucide/vue';
import { computed, nextTick, ref, watch } from 'vue';

import UsageChart from '@/components/server/UsageChart.vue';
import { Card } from '@/components/ui/card';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { formatCpu } from '@/lib/credits';
import { formatBytes, type PowerAction, type Tone, useNow, useServerLive, useServerStatus } from '@/lib/server-live';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

const props = defineProps<{ server: ServerSummary }>();

const live = useServerLive(props.server.uuid);
const status = useServerStatus(live, () => props.server.status);
const now = useNow(live.clockOffset);

const state = computed(() => live.state.value);
const power = computed(() => state.value?.state ?? null);
const ready = computed(() => live.connection.value === 'open' && state.value !== null);
const isUp = computed(() => power.value === 'running' || power.value === 'starting' || power.value === 'stopping');

const latest = computed(() => (isUp.value ? (live.samples.value.at(-1) ?? null) : null));
const cpuLimit = computed(() => state.value?.cpu_limit_percent ?? props.server.cpu_percent);
const memoryLimit = computed(() => state.value?.memory_limit_bytes ?? props.server.memory_mb * 1024 * 1024);
const diskLimit = computed(() => state.value?.disk_limit_bytes ?? props.server.disk_mb * 1024 * 1024);
const diskUsed = computed(() => state.value?.disk_bytes ?? 0);
const diskShare = computed(() => (diskLimit.value > 0 ? Math.min(100, (diskUsed.value / diskLimit.value) * 100) : 0));

const cpuPoints = computed(() => live.samples.value.map(([x, cpu]) => ({ x, y: cpu })));
const memoryPoints = computed(() => live.samples.value.map(([x, , memory]) => ({ x, y: memory })));

/** Network rates only show once Docker reported traffic; some engines always report none. */
const hasNetwork = computed(() => live.samples.value.some(([, , , rx, tx]) => rx > 0 || tx > 0));

function formatPercent(value: number): string {
    return `${value < 10 ? value.toFixed(1) : Math.round(value)}%`;
}

function percentTick(value: number): string {
    return `${Number(value.toFixed(1))}%`;
}

function memoryTick(value: number): string {
    return value === 0 ? '0' : formatBytes(value, 1);
}

const dots: Record<Tone, string> = {
    success: 'bg-success',
    info: 'bg-info',
    warning: 'bg-warning',
    destructive: 'bg-destructive',
    muted: 'bg-muted-foreground',
};

// Power: one action at a time, until the state moves on or the server refuses...
const pending = ref<PowerAction | null>(null);
let pendingTimer: ReturnType<typeof setTimeout> | undefined;

watch(power, () => {
    pending.value = null;
    clearTimeout(pendingTimer);
});

function send(action: PowerAction) {
    if (live.power(action)) {
        pending.value = action;
        clearTimeout(pendingTimer);
        pendingTimer = setTimeout(() => (pending.value = null), 10_000);
    }
}

const powerButtons = computed(() => {
    const idle = ready.value && pending.value === null;
    const up = power.value === 'running' || power.value === 'starting';

    return [
        { action: 'start' as const, label: 'Start', icon: Play, enabled: idle && power.value === 'stopped' },
        { action: 'restart' as const, label: 'Restart', icon: RotateCw, enabled: idle && up },
        power.value === 'stopping'
            ? { action: 'kill' as const, label: 'Kill', icon: Skull, enabled: ready.value, destructive: true }
            : { action: 'stop' as const, label: 'Stop', icon: Square, enabled: idle && up },
    ];
});

// The terminal follows new output until the reader scrolls up...
const output = ref<HTMLElement | null>(null);
const following = ref(true);
const unread = ref(0);

watch(
    () => live.lines.value,
    (lines, previous) => {
        if (following.value) {
            void nextTick(scrollToEnd);
        } else {
            unread.value += Math.max(1, lines.length - (previous?.length ?? 0));
        }
    },
);

function scrollToEnd() {
    output.value?.scrollTo({ top: output.value.scrollHeight });
    following.value = true;
    unread.value = 0;
}

function onScroll() {
    const element = output.value;

    if (element) {
        following.value = element.scrollHeight - element.scrollTop - element.clientHeight < 24;
        if (following.value) {
            unread.value = 0;
        }
    }
}

// Commands, with ↑/↓ through what was sent before...
const command = ref('');
const sent: string[] = [];
let browsing = -1;
const canCommand = computed(() => ready.value && status.value.commandHint === null);

function submit() {
    const text = command.value.trim();

    if (text === '' || !canCommand.value || !live.command(text)) {
        return;
    }

    if (sent[0] !== text) {
        sent.unshift(text);
        sent.splice(50);
    }
    browsing = -1;
    command.value = '';
    scrollToEnd();
}

function browse(direction: 1 | -1) {
    if (sent.length === 0) {
        return;
    }

    browsing = Math.max(-1, Math.min(sent.length - 1, browsing + direction));
    command.value = browsing === -1 ? '' : sent[browsing];
}

const placeholder = computed(() => {
    if (live.lines.value.length > 0) {
        return null;
    }

    return state.value === null || live.connection.value !== 'open' ? status.value.label : 'No output yet.';
});
</script>

<template>
    <div class="flex flex-col gap-4">
        <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,15rem)]">
            <Card class="min-w-0 gap-3 px-4 py-4">
                <div class="flex items-baseline justify-between gap-3">
                    <h3 class="text-sm font-medium text-muted-foreground">CPU</h3>
                    <p class="flex items-baseline gap-1.5 whitespace-nowrap">
                        <span class="text-xl font-bold tabular-nums">{{ formatPercent(latest?.[1] ?? 0) }}</span>
                        <span class="text-xs text-muted-foreground">of {{ formatCpu(cpuLimit) }}</span>
                    </p>
                </div>
                <UsageChart
                    label="CPU"
                    :points="cpuPoints"
                    :limit="cpuLimit"
                    scale="percent"
                    :now="now"
                    :format="formatPercent"
                    :format-tick="percentTick"
                />
            </Card>

            <Card class="min-w-0 gap-3 px-4 py-4">
                <div class="flex items-baseline justify-between gap-3">
                    <h3 class="text-sm font-medium text-muted-foreground">Memory</h3>
                    <p class="flex items-baseline gap-1.5 whitespace-nowrap">
                        <span class="text-xl font-bold tabular-nums">{{ formatBytes(latest?.[2] ?? 0) }}</span>
                        <span class="text-xs text-muted-foreground">of {{ formatBytes(memoryLimit) }}</span>
                    </p>
                </div>
                <UsageChart
                    label="Memory"
                    :points="memoryPoints"
                    :limit="memoryLimit"
                    scale="bytes"
                    :now="now"
                    :format="(value) => formatBytes(value, 2)"
                    :format-tick="memoryTick"
                />
            </Card>

            <Card class="min-w-0 gap-3 px-4 py-4 md:col-span-2 xl:col-span-1">
                <div class="flex items-baseline justify-between gap-3">
                    <h3 class="text-sm font-medium text-muted-foreground">Disk</h3>
                    <p class="flex items-baseline gap-1.5 whitespace-nowrap">
                        <span class="text-xl font-bold tabular-nums">{{ formatBytes(diskUsed) }}</span>
                        <span class="text-xs text-muted-foreground">of {{ formatBytes(diskLimit) }}</span>
                    </p>
                </div>
                <div class="flex flex-1 flex-col justify-between gap-4">
                    <dl class="grid grid-cols-2 gap-3">
                        <div class="flex flex-col gap-0.5">
                            <dt class="text-xs text-muted-foreground">Used</dt>
                            <dd class="text-sm font-semibold tabular-nums">{{ formatPercent(diskShare) }}</dd>
                        </div>
                        <div class="flex flex-col gap-0.5">
                            <dt class="text-xs text-muted-foreground">Free</dt>
                            <dd class="text-sm font-semibold tabular-nums">
                                {{ formatBytes(Math.max(0, diskLimit - diskUsed)) }}
                            </dd>
                        </div>
                        <template v-if="hasNetwork">
                            <div class="flex flex-col gap-0.5">
                                <dt class="text-xs text-muted-foreground">Network in</dt>
                                <dd class="text-sm font-semibold tabular-nums">
                                    {{ formatBytes(latest?.[3] ?? 0) }}/s
                                </dd>
                            </div>
                            <div class="flex flex-col gap-0.5">
                                <dt class="text-xs text-muted-foreground">Network out</dt>
                                <dd class="text-sm font-semibold tabular-nums">
                                    {{ formatBytes(latest?.[4] ?? 0) }}/s
                                </dd>
                            </div>
                        </template>
                    </dl>
                    <div class="h-2 overflow-hidden rounded-full bg-chart-1/15" role="presentation">
                        <div
                            class="h-full rounded-full bg-chart-1 transition-[width] duration-500"
                            :style="{ width: `${diskUsed > 0 ? Math.max(diskShare, 1.5) : 0}%` }"
                        />
                    </div>
                </div>
            </Card>
        </div>

        <section class="flex min-w-0 flex-col overflow-hidden rounded-xl border bg-card">
            <header class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b px-4 py-2.5">
                <div class="flex min-w-0 items-center gap-3">
                    <h2 class="text-sm font-semibold">Console</h2>
                    <span class="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground tabular-nums">
                        <span
                            :class="[
                                'size-1.5 shrink-0 rounded-full',
                                dots[status.tone],
                                status.pulsing && 'animate-pulse',
                            ]"
                        />
                        <span class="truncate">{{ status.label }}</span>
                    </span>
                </div>
                <div class="inline-flex overflow-hidden rounded-md border" role="group" aria-label="Power">
                    <button
                        v-for="button in powerButtons"
                        :key="button.action"
                        type="button"
                        :disabled="!button.enabled"
                        :class="[
                            'inline-flex h-8 items-center gap-1.5 border-l px-3 text-xs font-medium transition-colors first:border-l-0 disabled:pointer-events-none disabled:opacity-40',
                            button.destructive
                                ? 'text-destructive hover:bg-destructive/10'
                                : 'text-foreground hover:bg-muted',
                        ]"
                        @click="send(button.action)"
                    >
                        <RotateCw v-if="pending === button.action" class="size-3.5 animate-spin" aria-hidden="true" />
                        <component :is="button.icon" v-else class="size-3.5" aria-hidden="true" />
                        {{ button.label }}
                    </button>
                </div>
            </header>

            <p
                v-if="status.detail"
                :class="[
                    'border-b px-4 py-2 text-xs',
                    status.tone === 'destructive'
                        ? 'border-destructive/30 bg-destructive/10 text-destructive'
                        : 'bg-muted/40 text-muted-foreground',
                ]"
            >
                {{ status.detail }}
            </p>

            <div class="relative bg-sidebar py-3 text-sidebar-foreground">
                <!-- A whole number of lines tall, so the first visible line is never cut off -->
                <div
                    ref="output"
                    class="terminal overflow-y-auto px-4 font-mono text-[12.5px] leading-5 wrap-anywhere whitespace-pre-wrap"
                    role="log"
                    aria-live="polite"
                    @scroll="onScroll"
                >
                    <p
                        v-if="placeholder"
                        :class="[
                            'text-muted-foreground',
                            status.pulsing && placeholder === status.label && 'animate-pulse',
                        ]"
                    >
                        {{ placeholder }}
                    </p>
                    <div v-for="line in live.lines.value" :key="line.id">
                        <span v-for="(span, index) in line.spans" :key="index" :class="span.classes">{{
                            span.text
                        }}</span>
                    </div>
                </div>
                <button
                    v-if="!following"
                    type="button"
                    class="absolute right-4 bottom-3 inline-flex items-center gap-1.5 rounded-full border bg-background px-3 py-1 text-xs font-medium text-foreground shadow-sm transition-colors hover:bg-muted"
                    @click="scrollToEnd"
                >
                    <ArrowDown class="size-3.5" aria-hidden="true" />
                    {{ unread > 0 ? `${unread} new` : 'Jump to latest' }}
                </button>
            </div>

            <form class="flex items-center gap-2 border-t bg-sidebar px-4" @submit.prevent="submit">
                <span class="font-mono text-sm text-muted-foreground" aria-hidden="true">&gt;</span>
                <input
                    v-model="command"
                    :disabled="!canCommand"
                    :placeholder="canCommand ? 'Type a command…' : (status.commandHint ?? '')"
                    aria-label="Console command"
                    maxlength="1000"
                    autocomplete="off"
                    spellcheck="false"
                    class="h-11 min-w-0 flex-1 bg-transparent font-mono text-[13px] text-sidebar-foreground outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed"
                    @keydown.up.prevent="browse(1)"
                    @keydown.down.prevent="browse(-1)"
                />
            </form>
        </section>
    </div>
</template>

<style scoped>
.terminal {
    height: clamp(15rem, calc(100dvh - 30rem), 40rem);
    height: round(down, clamp(15rem, calc(100dvh - 30rem), 40rem), 1.25rem);
}
</style>
