<script setup lang="ts">
import { Coins, ReceiptText } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AppLayout from '@/layouts/AppLayout.vue';
import type { Credits, Paginator } from '@/types';

defineOptions({ layout: AppLayout });

interface Transaction {
    id: number;
    amount: Credits;
    amount_formatted: string;
    balance_after_formatted: string;
    kind: string;
    description: string;
    created_at: string;
}

defineProps<{ balance: Credits; balance_formatted: string; transactions: Paginator<Transaction> }>();

function kindLabel(kind: string) {
    return kind.replaceAll('_', ' ');
}

function date(value: string) {
    return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}
</script>

<template>
    <PageHeader title="Billing" description="Your credit balance and every charge or deposit on your account." />

    <div class="grid gap-4 md:grid-cols-[22rem_1fr]">
        <Card class="glow-primary">
            <CardHeader>
                <CardDescription class="flex items-center gap-2"
                    ><Coins class="size-4 text-primary" /> Available balance</CardDescription
                >
                <CardTitle class="font-heading text-4xl tabular-nums">{{ balance_formatted }}</CardTitle>
            </CardHeader>
            <CardContent class="flex flex-col gap-3">
                <p class="text-sm text-muted-foreground">Servers are billed hourly from this balance.</p>
                <Button disabled>Add credits</Button>
            </CardContent>
        </Card>
        <Card>
            <CardHeader>
                <CardTitle>How credits work</CardTitle>
            </CardHeader>
            <CardContent class="grid gap-3 text-sm text-muted-foreground sm:grid-cols-3">
                <p>
                    <span class="font-medium text-foreground">Hourly billing.</span> Prices are per month (730 hours)
                    and charged by the hour.
                </p>
                <p>
                    <span class="font-medium text-foreground">No surprises.</span> Every charge appears in the ledger
                    below.
                </p>
                <p>
                    <span class="font-medium text-foreground">Low balance?</span> Top up before servers are suspended.
                </p>
            </CardContent>
        </Card>
    </div>

    <div v-if="transactions.data.length > 0" class="flex flex-col gap-4">
        <div class="overflow-hidden rounded-lg border bg-card">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Date</TableHead>
                        <TableHead>Description</TableHead>
                        <TableHead class="hidden sm:table-cell">Type</TableHead>
                        <TableHead class="text-right">Amount</TableHead>
                        <TableHead class="hidden text-right md:table-cell">Balance</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="transaction in transactions.data" :key="transaction.id">
                        <TableCell class="whitespace-nowrap text-muted-foreground">{{
                            date(transaction.created_at)
                        }}</TableCell>
                        <TableCell>{{ transaction.description }}</TableCell>
                        <TableCell class="hidden capitalize text-muted-foreground sm:table-cell">{{
                            kindLabel(transaction.kind)
                        }}</TableCell>
                        <TableCell
                            :class="[
                                'text-right font-medium tabular-nums',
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
    </div>
    <EmptyState
        v-else
        :icon="ReceiptText"
        title="No transactions yet"
        description="Deposits, server charges and refunds will be listed here as they happen."
    />
</template>
