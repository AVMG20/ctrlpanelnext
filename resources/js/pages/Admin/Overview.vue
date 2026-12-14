<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowDownRight, ArrowUpRight } from '@lucide/vue';
import { VisArea, VisAxis, VisLine, VisStackedBar, VisXYContainer } from '@unovis/vue';
import { computed } from 'vue';

import PageHeader from '@/components/PageHeader.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import type { ChartConfig } from '@/components/ui/chart';
import {
    ChartContainer,
    ChartCrosshair,
    ChartTooltip,
    ChartTooltipContent,
    componentToString,
} from '@/components/ui/chart';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { UNITS_PER_CREDIT } from '@/lib/credits';
import type { Credits, ServerStatus } from '@/types';

defineOptions({ layout: AdminLayout });

interface PeriodTotal {
    amount: Credits;
    amount_formatted: string;
    previous_formatted: string;
    change_percent: number | null;
}

interface Stats {
    revenue: PeriodTotal;
    deposits: PeriodTotal;
    servers: { active: number; total: number; monthly_formatted: string };
    users: { total: number; new: number };
}

interface RevenueDay {
    date: string;
    amount: Credits;
    amount_formatted: string;
}

interface TopProduct {
    name: string;
    category: string;
    servers: number;
    monthly_formatted: string;
}

const props = defineProps<{
    stats: Stats;
    revenue: RevenueDay[];
    signups: { date: string; count: number }[];
    servers_by_status: { status: ServerStatus; count: number }[];
    top_products: TopProduct[];
}>();

/** One day on a chart: `y` is plotted, and the series' own key holds the text its tooltip shows. */
interface Point {
    x: number;
    y: number;
    revenue?: string;
    signups?: string;
}

const revenueConfig = { revenue: { label: 'Revenue', color: 'var(--chart-1)' } } satisfies ChartConfig;
const signupsConfig = { signups: { label: 'New users', color: 'var(--chart-1)' } } satisfies ChartConfig;

const dayLabel = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' });
const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
const precise = new Intl.NumberFormat(undefined, { maximumFractionDigits: 3 });

function formatTick(value: number): string {
    return Math.abs(value) >= 1000 ? compact.format(value) : precise.format(value);
}

/**
 * Round values covering the points, from zero (or the lowest point below it), for the y axis. Unovis
 * draws a gridline between every two labels unless it is handed the ticks, so the grid matches the labels...
 */
function niceTicks(points: Point[], integers = false): number[] {
    const lowest = Math.min(0, ...points.map((point) => point.y));
    const largest = Math.max(0, ...points.map((point) => point.y));
    const rough = Math.max(largest - lowest, integers ? 1 : 0.001) / 4;
    const magnitude = 10 ** Math.floor(Math.log10(rough));
    const step = Math.max(
        integers ? 1 : 0,
        ([1, 2, 2.5, 5, 10].find((factor) => factor * magnitude >= rough) ?? 10) * magnitude,
    );
    const first = Math.floor(lowest / step);
    const last = Math.max(first + 1, Math.ceil(largest / step));

    return Array.from({ length: last - first + 1 }, (_, index) => Number(((first + index) * step).toPrecision(12)));
}

function day(date: string): number {
    return Date.parse(`${date}T00:00:00Z`);
}

function formatDay(x: number | Date): string {
    return dayLabel.format(x);
}

const revenuePoints = computed<Point[]>(() =>
    props.revenue.map((entry) => ({
        x: day(entry.date),
        y: entry.amount / UNITS_PER_CREDIT,
        revenue: entry.amount_formatted,
    })),
);
const signupPoints = computed<Point[]>(() =>
    props.signups.map((entry) => ({ x: day(entry.date), y: entry.count, signups: String(entry.count) })),
);

const revenueTicks = computed(() => niceTicks(revenuePoints.value));
const signupTicks = computed(() => niceTicks(signupPoints.value, true));

const hasRevenue = computed(() => props.revenue.some((entry) => entry.amount !== 0));
const hasSignups = computed(() => props.signups.some((entry) => entry.count > 0));

/** A week apart, counted back from today so the latest day is always labelled, and never crowded on a phone. */
const dayTicks = computed(() => {
    const last = revenuePoints.value.length - 1;

    return revenuePoints.value.filter((_, index) => (last - index) % 7 === 0).map((point) => point.x);
});

const tooltipOptions = { labelFormatter: formatDay, indicator: 'line' as const };
const revenueTooltip = componentToString(revenueConfig, ChartTooltipContent, tooltipOptions);
const signupsTooltip = componentToString(signupsConfig, ChartTooltipContent, tooltipOptions);

const largestStatus = computed(() => Math.max(1, ...props.servers_by_status.map((entry) => entry.count)));
const largestProduct = computed(() => Math.max(1, ...props.top_products.map((entry) => entry.servers)));

function share(value: number, largest: number): string {
    return `${Math.max(2, (value / largest) * 100)}%`;
}

const tiles = computed(() => [
    {
        label: 'Revenue',
        value: props.stats.revenue.amount_formatted,
        unit: 'credits',
        change: props.stats.revenue.change_percent,
        note:
            props.stats.revenue.change_percent === null
                ? 'Nothing in the 30 days before'
                : `vs ${props.stats.revenue.previous_formatted} the 30 days before`,
    },
    {
        label: 'Deposits',
        value: props.stats.deposits.amount_formatted,
        unit: 'credits',
        change: props.stats.deposits.change_percent,
        note:
            props.stats.deposits.change_percent === null
                ? 'Nothing in the 30 days before'
                : `vs ${props.stats.deposits.previous_formatted} the 30 days before`,
    },
    {
        label: 'Active servers',
        value: String(props.stats.servers.active),
        unit: `of ${props.stats.servers.total}`,
        change: null,
        note: `${props.stats.servers.monthly_formatted} credits a month`,
    },
    {
        label: 'Users',
        value: String(props.stats.users.total),
        unit: '',
        change: null,
        note: `${props.stats.users.new} new in 30 days`,
    },
]);

const chartClass =
    'aspect-auto h-56 w-full [--vis-axis-grid-color:var(--border)] [--vis-axis-tick-color:var(--border)] [--vis-axis-tick-label-color:var(--muted-foreground)] [--vis-axis-tick-label-font-size:11px] [--vis-crosshair-line-stroke-color:var(--muted-foreground)]';
</script>

<template>
    <PageHeader title="Overview" description="How your store did over the last 30 days." />

    <div class="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
        <Card v-for="tile in tiles" :key="tile.label" class="min-w-0 gap-2 py-4 sm:py-5">
            <CardHeader class="px-4 sm:px-5">
                <CardTitle class="text-sm font-medium text-muted-foreground">{{ tile.label }}</CardTitle>
            </CardHeader>
            <CardContent class="flex flex-col gap-1.5 px-4 sm:px-5">
                <p class="flex flex-wrap items-baseline gap-x-1.5">
                    <span class="text-2xl font-bold tabular-nums">{{ tile.value }}</span>
                    <span v-if="tile.unit" class="text-sm text-muted-foreground">{{ tile.unit }}</span>
                </p>
                <p class="flex flex-wrap items-center gap-x-1.5 text-xs text-muted-foreground">
                    <span
                        v-if="tile.change !== null"
                        :class="[
                            'inline-flex items-center font-medium tabular-nums',
                            tile.change >= 0 ? 'text-success' : 'text-destructive',
                        ]"
                    >
                        <ArrowUpRight v-if="tile.change >= 0" class="size-3.5" aria-hidden="true" />
                        <ArrowDownRight v-else class="size-3.5" aria-hidden="true" />
                        {{ tile.change >= 0 ? '+' : '' }}{{ tile.change }}%
                    </span>
                    <span>{{ tile.note }}</span>
                </p>
            </CardContent>
        </Card>
    </div>

    <div class="grid gap-4 lg:grid-cols-3">
        <Card class="min-w-0 lg:col-span-2">
            <CardHeader>
                <CardTitle>Revenue per day</CardTitle>
                <CardDescription>Credits spent on servers, less refunds</CardDescription>
            </CardHeader>
            <CardContent>
                <ChartContainer v-if="hasRevenue" :config="revenueConfig" :class="chartClass" cursor>
                    <VisXYContainer
                        :data="revenuePoints"
                        :margin="{ left: 4, right: 12 }"
                        :y-domain="[revenueTicks[0], revenueTicks.at(-1)]"
                    >
                        <VisArea
                            :x="(d: Point) => d.x"
                            :y="(d: Point) => d.y"
                            :color="revenueConfig.revenue.color"
                            :opacity="0.12"
                            curve-type="linear"
                        />
                        <VisLine
                            :x="(d: Point) => d.x"
                            :y="(d: Point) => d.y"
                            :color="revenueConfig.revenue.color"
                            :line-width="2"
                            curve-type="linear"
                        />
                        <VisAxis
                            type="x"
                            :tick-values="dayTicks"
                            :tick-format="formatDay"
                            :tick-line="false"
                            :domain-line="false"
                            :grid-line="false"
                        />
                        <VisAxis
                            type="y"
                            :tick-values="revenueTicks"
                            :tick-format="formatTick"
                            :tick-line="false"
                            :domain-line="false"
                        />
                        <ChartTooltip />
                        <ChartCrosshair
                            :template="revenueTooltip"
                            :color="revenueConfig.revenue.color"
                            :hide-when-far-from-pointer="false"
                        />
                    </VisXYContainer>
                </ChartContainer>
                <p v-else class="flex h-56 items-center justify-center text-sm text-muted-foreground">
                    No revenue in the last 30 days yet.
                </p>
                <table class="sr-only">
                    <caption>
                        Revenue per day, in credits
                    </caption>
                    <tr v-for="entry in revenue" :key="entry.date">
                        <th scope="row">{{ formatDay(day(entry.date)) }}</th>
                        <td>{{ entry.amount_formatted }}</td>
                    </tr>
                </table>
            </CardContent>
        </Card>

        <Card class="min-w-0">
            <CardHeader>
                <CardTitle>New users per day</CardTitle>
                <CardDescription>Accounts created</CardDescription>
            </CardHeader>
            <CardContent>
                <ChartContainer v-if="hasSignups" :config="signupsConfig" :class="chartClass">
                    <VisXYContainer
                        :data="signupPoints"
                        :margin="{ left: 4, right: 12 }"
                        :y-domain="[signupTicks[0], signupTicks.at(-1)]"
                    >
                        <VisStackedBar
                            :x="(d: Point) => d.x"
                            :y="(d: Point) => d.y"
                            :color="signupsConfig.signups.color"
                            :rounded-corners="4"
                            :bar-max-width="24"
                            :bar-padding="0.2"
                        />
                        <VisAxis
                            type="x"
                            :tick-values="dayTicks"
                            :tick-format="formatDay"
                            :tick-line="false"
                            :domain-line="false"
                            :grid-line="false"
                        />
                        <VisAxis
                            type="y"
                            :tick-values="signupTicks"
                            :tick-format="formatTick"
                            :tick-line="false"
                            :domain-line="false"
                        />
                        <ChartTooltip />
                        <ChartCrosshair :template="signupsTooltip" color="#0000" :hide-when-far-from-pointer="false" />
                    </VisXYContainer>
                </ChartContainer>
                <p v-else class="flex h-56 items-center justify-center text-sm text-muted-foreground">
                    No new users in the last 30 days.
                </p>
                <table class="sr-only">
                    <caption>
                        New users per day
                    </caption>
                    <tr v-for="entry in signups" :key="entry.date">
                        <th scope="row">{{ formatDay(day(entry.date)) }}</th>
                        <td>{{ entry.count }}</td>
                    </tr>
                </table>
            </CardContent>
        </Card>
    </div>

    <div class="grid gap-4 lg:grid-cols-2">
        <Card class="min-w-0">
            <CardHeader>
                <CardTitle>Servers by status</CardTitle>
                <CardDescription>Every server in the store</CardDescription>
            </CardHeader>
            <CardContent>
                <ul v-if="servers_by_status.length" class="flex flex-col gap-3">
                    <li
                        v-for="entry in servers_by_status"
                        :key="entry.status"
                        class="grid grid-cols-[7.5rem_1fr_auto] items-center gap-3"
                    >
                        <span><ServerStatusBadge :status="entry.status" /></span>
                        <span class="h-2 overflow-hidden rounded-full bg-muted">
                            <span
                                class="block h-full rounded-full bg-chart-1"
                                :style="{ width: share(entry.count, largestStatus) }"
                            />
                        </span>
                        <span class="text-right text-sm font-semibold tabular-nums">{{ entry.count }}</span>
                    </li>
                </ul>
                <p v-else class="py-8 text-center text-sm text-muted-foreground">No servers yet.</p>
            </CardContent>
        </Card>

        <Card class="min-w-0">
            <CardHeader>
                <CardTitle>Top products</CardTitle>
                <CardDescription>By active servers</CardDescription>
            </CardHeader>
            <CardContent>
                <ul v-if="top_products.length" class="flex flex-col gap-4">
                    <li
                        v-for="product in top_products"
                        :key="`${product.category}-${product.name}`"
                        class="grid gap-1.5"
                    >
                        <div class="flex items-baseline justify-between gap-3 text-sm">
                            <span class="min-w-0 truncate">
                                <span class="font-medium">{{ product.name }}</span>
                                <span class="text-muted-foreground"> · {{ product.category }}</span>
                            </span>
                            <span class="shrink-0 text-muted-foreground tabular-nums">
                                <span class="font-semibold text-foreground">{{ product.servers }}</span>
                                {{ product.servers === 1 ? 'server' : 'servers' }} · {{ product.monthly_formatted }}/mo
                            </span>
                        </div>
                        <span class="h-2 overflow-hidden rounded-full bg-muted">
                            <span
                                class="block h-full rounded-full bg-chart-1"
                                :style="{ width: share(product.servers, largestProduct) }"
                            />
                        </span>
                    </li>
                </ul>
                <p v-else class="py-8 text-center text-sm text-muted-foreground">
                    No active servers yet.
                    <Link href="/admin/products" class="underline underline-offset-4 hover:text-foreground"
                        >Manage products</Link
                    >
                </p>
            </CardContent>
        </Card>
    </div>
</template>
