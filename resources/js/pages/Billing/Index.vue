<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Coins, Flame, Hourglass, ReceiptText, Server, ShieldAlert, TriangleAlert, Wallet } from '@lucide/vue';
import { ref } from 'vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AppLayout from '@/layouts/AppLayout.vue';
import { formatDateTime } from '@/lib/dates';
import type { Credits, LedgerEntry, Paginator, ServerStatus, SuspensionReason, TransactionKind } from '@/types';

defineOptions({ layout: AppLayout });

interface Burn {
    monthly: Credits;
    monthly_formatted: string;
    hourly_formatted: string;
    runs_out_at: string | null;
    hours_left: number | null;
    is_low: boolean;
}

interface ServerCost {
    uuid: string;
    name: string;
    status: ServerStatus;
    suspension_reason: SuspensionReason | null;
    monthly_formatted: string;
    hourly_formatted: string;
    paid_until: string | null;
    refund_formatted: string;
}

const props = defineProps<{
    balance: Credits;
    balance_formatted: string;
    burn: Burn;
    servers: ServerCost[];
    previewed_at: string;
    hours_per_month: number;
    transactions: Paginator<LedgerEntry>;
}>();

const kinds: Record<TransactionKind, string> = {
    deposit: 'Deposit',
    admin_adjustment: 'Adjustment',
    purchase: 'Purchase',
    setup_fee: 'Setup fee',
    server_charge: 'Hourly charge',
    refund: 'Refund',
};

const cancelling = ref<string | null>(null);
const processing = ref(false);

function runway(hours: number): string {
    if (hours < 1) {
        return 'Less than an hour';
    }

    if (hours < 48) {
        return `${hours} ${hours === 1 ? 'hour' : 'hours'}`;
    }

    const days = Math.floor(hours / 24);

    return `${days} days`;
}

function openCancellation(server: ServerCost) {
    cancelling.value = server.uuid;
    router.reload({ only: ['servers', 'previewed_at'] });
}

function closeCancellation(open: boolean) {
    if (!open) {
        cancelling.value = null;
    }
}

function confirmCancellation() {
    if (!cancelling.value) {
        return;
    }

    router.post(
        `/billing/servers/${cancelling.value}/cancellation`,
        { previewed_at: props.previewed_at },
        {
            preserveScroll: true,
            onStart: () => (processing.value = true),
            onFinish: () => {
                processing.value = false;
                cancelling.value = null;
            },
        },
    );
}

function selected(): ServerCost | undefined {
    return props.servers.find((server) => server.uuid === cancelling.value);
}
</script>

<template>
    <PageHeader title="Billing" description="Your credits, what your servers cost, and every charge on your account." />

    <Alert v-if="burn.is_low" class="border-warning/30 bg-warning/10">
        <TriangleAlert class="text-warning" />
        <AlertTitle class="text-warning">Your credits are running low</AlertTitle>
        <AlertDescription>
            At your current usage your balance runs out in about
            {{ runway(burn.hours_left ?? 0).toLowerCase() }}. Servers that can't pay their next hour are suspended until
            you add credits.
        </AlertDescription>
    </Alert>

    <div class="grid gap-4 md:grid-cols-3">
        <Card class="press-shadow gap-2">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle class="text-sm font-medium text-muted-foreground">Balance</CardTitle>
                <Wallet class="size-4 text-primary" />
            </CardHeader>
            <CardContent>
                <p class="font-heading text-3xl font-semibold tabular-nums">{{ balance_formatted }}</p>
                <p class="mt-1 text-xs text-muted-foreground">Credits available</p>
            </CardContent>
        </Card>
        <Card class="gap-2">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle class="text-sm font-medium text-muted-foreground">Burn rate</CardTitle>
                <Flame class="size-4 text-primary" />
            </CardHeader>
            <CardContent>
                <p class="font-heading text-3xl font-semibold tabular-nums">
                    {{ burn.hourly_formatted
                    }}<span class="ml-1 text-sm font-normal text-muted-foreground">/ hour</span>
                </p>
                <p class="mt-1 text-xs text-muted-foreground tabular-nums">
                    {{ burn.monthly_formatted }} credits per month ({{ hours_per_month }} hours)
                </p>
            </CardContent>
        </Card>
        <Card class="gap-2">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle class="text-sm font-medium text-muted-foreground">Runway</CardTitle>
                <Hourglass :class="['size-4', burn.is_low ? 'text-warning' : 'text-primary']" />
            </CardHeader>
            <CardContent>
                <template v-if="burn.hours_left !== null">
                    <p :class="['font-heading text-3xl font-semibold tabular-nums', burn.is_low && 'text-warning']">
                        {{ runway(burn.hours_left) }}
                    </p>
                    <p v-if="burn.runs_out_at" class="mt-1 text-xs text-muted-foreground">
                        Runs out around {{ formatDateTime(burn.runs_out_at) }}
                    </p>
                </template>
                <template v-else>
                    <p class="font-heading text-3xl font-semibold">—</p>
                    <p class="mt-1 text-xs text-muted-foreground">No servers are billing right now</p>
                </template>
            </CardContent>
        </Card>
    </div>

    <div class="grid gap-4 lg:grid-cols-[1fr_20rem]">
        <Card>
            <CardHeader>
                <CardTitle>Server costs</CardTitle>
                <CardDescription>
                    Each server is paid an hour ahead. Cancel early and the unused time is refunded.
                </CardDescription>
            </CardHeader>
            <CardContent>
                <div v-if="servers.length > 0" class="overflow-hidden rounded-lg border">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead class="w-full">Server</TableHead>
                                <TableHead class="text-right">Per hour</TableHead>
                                <TableHead class="hidden text-right sm:table-cell">Per month</TableHead>
                                <TableHead class="hidden md:table-cell">Paid until</TableHead>
                                <TableHead class="w-0" />
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            <TableRow v-for="server in servers" :key="server.uuid">
                                <TableCell>
                                    <div class="flex flex-col gap-1">
                                        <Link
                                            :href="`/servers/${server.uuid}`"
                                            class="font-medium hover:text-primary hover:underline"
                                            >{{ server.name }}</Link
                                        >
                                        <div class="flex flex-wrap items-center gap-1.5">
                                            <ServerStatusBadge :status="server.status" />
                                            <Badge
                                                v-if="server.suspension_reason === 'admin'"
                                                variant="outline"
                                                class="gap-1 text-xs"
                                            >
                                                <ShieldAlert class="size-3" /> By an admin
                                            </Badge>
                                        </div>
                                    </div>
                                </TableCell>
                                <TableCell class="text-right tabular-nums">{{ server.hourly_formatted }}</TableCell>
                                <TableCell class="hidden text-right tabular-nums sm:table-cell">
                                    {{ server.monthly_formatted }}
                                </TableCell>
                                <TableCell class="hidden text-muted-foreground md:table-cell">
                                    {{ server.paid_until ? formatDateTime(server.paid_until) : '—' }}
                                </TableCell>
                                <TableCell class="text-right">
                                    <Button
                                        variant="ghost"
                                        size="sm"
                                        class="text-muted-foreground hover:text-destructive"
                                        @click="openCancellation(server)"
                                    >
                                        Cancel
                                    </Button>
                                </TableCell>
                            </TableRow>
                        </TableBody>
                    </Table>
                </div>
                <EmptyState
                    v-else
                    :icon="Server"
                    title="No servers billing"
                    description="Servers you order are billed hourly from your balance."
                >
                    <Button as-child size="sm"><Link href="/">Browse the store</Link></Button>
                </EmptyState>
            </CardContent>
        </Card>

        <Card class="border-dashed">
            <CardHeader>
                <CardTitle class="flex items-center gap-2"><Coins class="size-4 text-primary" /> Add credits</CardTitle>
                <CardDescription>Online payments are coming soon.</CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-3 text-sm text-muted-foreground">
                <p>
                    For now, top-ups are handled by the store's team. Get in touch with them and they'll add credits to
                    your balance.
                </p>
                <p>Suspended servers start billing again on their own as soon as your balance covers them.</p>
                <Button disabled variant="outline">Pay online</Button>
            </CardContent>
        </Card>
    </div>

    <div class="flex flex-col gap-4">
        <h2 class="text-lg font-semibold">Ledger</h2>
        <template v-if="transactions.data.length > 0">
            <div class="overflow-hidden rounded-lg border bg-card">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>Date</TableHead>
                            <TableHead class="w-full">Description</TableHead>
                            <TableHead class="hidden lg:table-cell">Server</TableHead>
                            <TableHead class="text-right">Amount</TableHead>
                            <TableHead class="hidden text-right md:table-cell">Balance after</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow v-for="transaction in transactions.data" :key="transaction.id">
                            <TableCell class="whitespace-nowrap text-muted-foreground tabular-nums">
                                {{ formatDateTime(transaction.created_at) }}
                            </TableCell>
                            <TableCell class="min-w-48 whitespace-normal">
                                <div class="flex flex-col">
                                    <span>{{ transaction.description }}</span>
                                    <span class="text-xs text-muted-foreground">{{ kinds[transaction.kind] }}</span>
                                </div>
                            </TableCell>
                            <TableCell class="hidden text-muted-foreground lg:table-cell">
                                {{ transaction.server ?? '—' }}
                            </TableCell>
                            <TableCell
                                :class="[
                                    'text-right font-medium whitespace-nowrap tabular-nums',
                                    transaction.amount < 0 ? 'text-destructive' : 'text-success',
                                ]"
                            >
                                {{ transaction.amount > 0 ? '+' : '' }}{{ transaction.amount_formatted }}
                            </TableCell>
                            <TableCell class="hidden text-right text-muted-foreground tabular-nums md:table-cell">
                                {{ transaction.balance_after_formatted }}
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
            </div>
            <PaginationLinks :links="transactions.links" />
        </template>
        <EmptyState
            v-else
            :icon="ReceiptText"
            title="No transactions yet"
            description="Deposits, hourly charges and refunds will be listed here as they happen."
        />
    </div>

    <Dialog :open="cancelling !== null" @update:open="closeCancellation">
        <DialogContent v-if="selected()">
            <DialogHeader>
                <DialogTitle>Cancel {{ selected()?.name }}?</DialogTitle>
                <DialogDescription>
                    The server stops right away and is removed. This can't be undone.
                </DialogDescription>
            </DialogHeader>
            <div class="flex items-center justify-between rounded-lg border bg-muted/40 px-4 py-3">
                <span class="text-sm text-muted-foreground">Refunded for unused prepaid time</span>
                <span class="font-heading text-xl font-semibold text-success tabular-nums">
                    +{{ selected()?.refund_formatted }}
                </span>
            </div>
            <DialogFooter>
                <DialogClose as-child>
                    <Button variant="outline">Keep server</Button>
                </DialogClose>
                <Button variant="destructive" :disabled="processing" @click="confirmCancellation">
                    Cancel server
                </Button>
            </DialogFooter>
        </DialogContent>
    </Dialog>
</template>
