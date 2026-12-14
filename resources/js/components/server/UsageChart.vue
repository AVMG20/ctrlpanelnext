<script setup lang="ts">
import { VisArea, VisAxis, VisLine, VisXYContainer } from '@unovis/vue';
import { useId } from 'reka-ui';
import { computed, h, ref, render, watch } from 'vue';

import type { ChartConfig } from '@/components/ui/chart';
import { ChartContainer, ChartCrosshair, ChartTooltip, ChartTooltipContent } from '@/components/ui/chart';

/** One point on the chart: `x` in Unix milliseconds. */
export interface UsagePoint {
    x: number;
    y: number;
}

const props = defineProps<{
    label: string;
    points: UsagePoint[];
    /** The plan's limit; the tooltip notes values above it. */
    limit: number;
    /** Bytes step in powers of two (256 MB, 512 MB, 1 GB, …), percentages in round decimals. */
    scale: 'percent' | 'bytes';
    /** The end of the time shown, in Unix milliseconds. */
    now: number;
    format: (value: number) => string;
    formatTick: (value: number) => string;
}>();

const WINDOW_MS = 60 * 60 * 1000;
/** Enough points for a smooth hour on any screen; more only costs rendering. */
const MAX_POINTS = 600;

const gradient = `usage-fill-${useId().replace(/[^a-zA-Z0-9-]/g, '')}`;
const svgDefs = `<linearGradient id="${gradient}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0%" stop-color="var(--chart-1)" stop-opacity="0.28" />
    <stop offset="100%" stop-color="var(--chart-1)" stop-opacity="0" />
</linearGradient>`;

const config = computed(() => ({ value: { label: props.label, color: 'var(--chart-1)' } }) satisfies ChartConfig);

/** Bucket widths for long spans, so an hour never draws more than `MAX_POINTS` points. */
const BUCKETS_MS = [1_000, 2_000, 5_000, 10_000, 15_000];
/** How long the peak must stay under half the scale before the scale shrinks. */
const SHRINK_AFTER_MS = 30_000;

/**
 * The visible samples. Long spans merge into time-aligned buckets that keep their peak, so a short
 * spike never averages away and older buckets don't change shape as new samples arrive.
 */
const samples = computed<UsagePoint[]>(() => {
    const start = props.now - WINDOW_MS;
    const points = props.points.filter((point) => point.x >= start);
    const span = (points.at(-1)?.x ?? 0) - (points[0]?.x ?? 0);
    const bucket = BUCKETS_MS.find((width) => span / width <= MAX_POINTS) ?? BUCKETS_MS.at(-1)!;

    if (points.length <= MAX_POINTS) {
        return points;
    }

    const merged: UsagePoint[] = [];
    for (const point of points) {
        const x = Math.ceil(point.x / bucket) * bucket;
        const last = merged.at(-1);

        if (last?.x === x) {
            last.y = Math.max(last.y, point.y);
        } else {
            merged.push({ x, y: point.y });
        }
    }

    return merged;
});

/** From the oldest sample (at most an hour back) to now, so the line always spans the chart. */
const xDomain = computed<[number, number]>(() => [samples.value[0]?.x ?? props.now - 60_000, props.now]);

const MIB = 1024 * 1024;

/** A round top for the scale: the peak plus headroom, never below a small minimum so idle noise doesn't look like spikes. */
function niceTop(peak: number): number {
    const floor = props.scale === 'bytes' ? 512 * MIB : 10;
    const half = Math.max(floor, peak * 1.2) / 2;

    return 2 * (props.scale === 'bytes' ? binaryStep(half) : decimalStep(half));
}

function decimalStep(rough: number): number {
    const magnitude = 10 ** Math.floor(Math.log10(rough));

    return ([1, 2, 2.5, 5, 10].find((factor) => factor * magnitude >= rough) ?? 10) * magnitude;
}

function binaryStep(rough: number): number {
    let step = 128 * MIB;
    while (step < rough) {
        step *= 2;
    }

    return step;
}

// The scale grows the moment a sample needs it, but only shrinks once the peak stayed low for a while, so it doesn't jump every tick...
const peak = computed(() => Math.max(0, ...samples.value.map((point) => point.y)));
const top = ref(niceTop(peak.value));
let lowSince: number | null = null;

watch([peak, () => props.now], () => {
    const needed = niceTop(peak.value);

    if (needed > top.value) {
        top.value = needed;
        lowSince = null;
    } else if (needed < top.value && peak.value < top.value / 2) {
        lowSince ??= props.now;
        if (props.now - lowSince >= SHRINK_AFTER_MS) {
            top.value = needed;
            lowSince = null;
        }
    } else {
        lowSince = null;
    }
});

const yTicks = computed(() => [0, top.value / 2, top.value]);

const xTicks = computed(() => {
    const [start, end] = xDomain.value;

    return [start, (start + end) / 2, end];
});

function ago(value: number | Date): string {
    const seconds = Math.round((props.now - Number(value)) / 1000);

    if (seconds < 5) {
        return 'now';
    }

    return seconds < 90 ? `${seconds}s ago` : `${Math.round(seconds / 60)}m ago`;
}

const time = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

/** Renders the shadcn tooltip for the hovered point; live data changes every second, so nothing is cached. */
function tooltip(point: UsagePoint): string {
    const element = document.createElement('div');
    render(
        h(ChartTooltipContent, {
            payload: { value: point.y > props.limit ? `${props.format(point.y)} · over limit` : props.format(point.y) },
            config: config.value,
            x: point.x,
            labelFormatter: (x: number | Date) => time.format(x),
            indicator: 'line',
        }),
        element,
    );

    return element.innerHTML;
}
</script>

<template>
    <ChartContainer
        v-if="samples.length > 1"
        :config="config"
        cursor
        class="aspect-auto h-28 w-full min-w-0 [--vis-axis-grid-color:color-mix(in_oklab,var(--border)_70%,transparent)] [--vis-axis-tick-label-color:var(--muted-foreground)] [--vis-axis-tick-label-font-size:10px] [--vis-crosshair-line-stroke-color:var(--muted-foreground)]"
    >
        <VisXYContainer
            :data="samples"
            :x-domain="xDomain"
            :y-domain="[0, yTicks[2]]"
            :svg-defs="svgDefs"
            :duration="0"
            :margin="{ top: 6, right: 2 }"
        >
            <VisArea
                :x="(d: UsagePoint) => d.x"
                :y="(d: UsagePoint) => d.y"
                :color="`url(#${gradient})`"
                curve-type="monotoneX"
                :duration="0"
            />
            <VisLine
                :x="(d: UsagePoint) => d.x"
                :y="(d: UsagePoint) => d.y"
                :color="config.value.color"
                :line-width="1.5"
                curve-type="monotoneX"
                :duration="0"
            />
            <VisAxis
                type="x"
                :tick-values="xTicks"
                :tick-format="ago"
                :tick-line="false"
                :domain-line="false"
                :grid-line="false"
                :duration="0"
            />
            <VisAxis type="y" :tick-values="yTicks" :tick-format="formatTick" :tick-line="false" :domain-line="false" />
            <ChartTooltip />
            <ChartCrosshair :template="tooltip" :color="config.value.color" :hide-when-far-from-pointer="false" />
        </VisXYContainer>
    </ChartContainer>
    <p v-else class="flex h-28 items-center justify-center text-xs text-muted-foreground">Collecting data…</p>
</template>
