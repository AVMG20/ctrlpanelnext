<script setup lang="ts">
import { Form, Link, useForm } from '@inertiajs/vue3';
import { ArrowLeft, Coins, LoaderCircle, ReceiptText, Server } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatDateTime } from '@/lib/dates';
import type { Credits, LedgerEntry, Paginator, ServerStatus, SuspensionReason } from '@/types';

defineOptions({ layout: AdminLayout });

interface UserDetail {
    id: number;
    name: string;
    email: string;
    is_admin: boolean;
    email_verified_at: string | null;
    created_at: string;
    balance: Credits;
    balance_formatted: string;
    monthly_burn_formatted: string;
    runs_out_at: string | null;
}

interface UserServer {
    uuid: string;
    name: string;
    status: ServerStatus;
    suspension_reason: SuspensionReason | null;
    monthly_formatted: string;
    paid_until: string | null;
}

const props = defineProps<{ user: UserDetail; servers: UserServer[]; transactions: Paginator<LedgerEntry> }>();

const profile = useForm({ name: props.user.name, email: props.user.email, is_admin: props.user.is_admin });

function saveProfile() {
    profile.put(`/admin/users/${props.user.id}`, { preserveScroll: true });
}
</script>

<template>
    <div>
        <Link
            href="/admin/users"
            class="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
            <ArrowLeft class="size-4" /> Users
        </Link>
    </div>
    <PageHeader :title="user.name" :description="`Customer since ${formatDateTime(user.created_at)}`" />

    <div class="grid gap-4 md:grid-cols-3">
        <Card class="press-shadow gap-2">
            <CardHeader><CardTitle class="text-sm font-medium text-muted-foreground">Balance</CardTitle></CardHeader>
            <CardContent>
                <p
                    :class="[
                        'font-heading text-3xl font-semibold tabular-nums',
                        user.balance < 0 && 'text-destructive',
                    ]"
                >
                    {{ user.balance_formatted }}
                </p>
            </CardContent>
        </Card>
        <Card class="gap-2">
            <CardHeader
                ><CardTitle class="text-sm font-medium text-muted-foreground">Monthly burn</CardTitle></CardHeader
            >
            <CardContent>
                <p class="font-heading text-3xl font-semibold tabular-nums">{{ user.monthly_burn_formatted }}</p>
            </CardContent>
        </Card>
        <Card class="gap-2">
            <CardHeader><CardTitle class="text-sm font-medium text-muted-foreground">Runs out</CardTitle></CardHeader>
            <CardContent>
                <p class="font-heading text-xl font-semibold">
                    {{ user.runs_out_at ? formatDateTime(user.runs_out_at) : '—' }}
                </p>
            </CardContent>
        </Card>
    </div>

    <div class="grid gap-6 lg:grid-cols-2">
        <Card>
            <CardHeader>
                <CardTitle>Profile</CardTitle>
                <CardDescription>Name, email and access to the admin area.</CardDescription>
            </CardHeader>
            <form class="flex flex-col gap-6" @submit.prevent="saveProfile">
                <CardContent class="flex flex-col gap-4">
                    <div class="grid content-start gap-2">
                        <Label for="name">Name</Label>
                        <Input id="name" v-model="profile.name" required />
                        <InputError :message="profile.errors.name" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="email">Email</Label>
                        <Input id="email" v-model="profile.email" type="email" required />
                        <InputError :message="profile.errors.email" />
                    </div>
                    <div class="flex items-center justify-between gap-4 rounded-lg border px-4 py-3">
                        <div>
                            <Label for="is_admin">Administrator</Label>
                            <p class="text-xs text-muted-foreground">Can manage the store, users and servers.</p>
                        </div>
                        <Switch id="is_admin" v-model="profile.is_admin" />
                    </div>
                    <InputError :message="profile.errors.is_admin" />
                </CardContent>
                <CardFooter>
                    <Button type="submit" :disabled="profile.processing || !profile.isDirty">
                        <LoaderCircle v-if="profile.processing" class="animate-spin" />
                        Save changes
                    </Button>
                </CardFooter>
            </form>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle class="flex items-center gap-2"
                    ><Coins class="size-4 text-primary" /> Adjust credits</CardTitle
                >
                <CardDescription>
                    Add or deduct credits. The user is notified with your reason, and suspended servers resume when the
                    new balance covers them.
                </CardDescription>
            </CardHeader>
            <Form
                v-slot="{ errors, processing }"
                :action="`/admin/users/${user.id}/credit-adjustments`"
                method="post"
                reset-on-success
                :options="{ preserveScroll: true }"
                class="flex flex-col gap-6"
            >
                <CardContent class="flex flex-col gap-4">
                    <div class="grid content-start gap-2">
                        <Label for="amount">Amount</Label>
                        <Input id="amount" name="amount" inputmode="decimal" placeholder="25 or -5.5" required />
                        <p class="text-xs text-muted-foreground">In credits, up to three decimals. Negative deducts.</p>
                        <InputError :message="errors.amount" />
                    </div>
                    <div class="grid content-start gap-2">
                        <Label for="reason">Reason</Label>
                        <Input id="reason" name="reason" placeholder="Bank transfer #1042" required maxlength="255" />
                        <InputError :message="errors.reason" />
                    </div>
                </CardContent>
                <CardFooter>
                    <Button type="submit" :disabled="processing">
                        <LoaderCircle v-if="processing" class="animate-spin" />
                        Record adjustment
                    </Button>
                </CardFooter>
            </Form>
        </Card>
    </div>

    <Card>
        <CardHeader><CardTitle>Servers</CardTitle></CardHeader>
        <CardContent>
            <div v-if="servers.length > 0" class="overflow-hidden rounded-lg border">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead class="w-full">Server</TableHead>
                            <TableHead>Status</TableHead>
                            <TableHead class="text-right">Per month</TableHead>
                            <TableHead class="hidden md:table-cell">Paid until</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow v-for="server in servers" :key="server.uuid">
                            <TableCell class="font-medium">{{ server.name }}</TableCell>
                            <TableCell>
                                <div class="flex items-center gap-2">
                                    <ServerStatusBadge :status="server.status" />
                                    <span v-if="server.suspension_reason" class="text-xs text-muted-foreground">
                                        {{ server.suspension_reason === 'admin' ? 'by an admin' : 'out of credits' }}
                                    </span>
                                </div>
                            </TableCell>
                            <TableCell class="text-right tabular-nums">{{ server.monthly_formatted }}</TableCell>
                            <TableCell class="hidden text-muted-foreground md:table-cell">
                                {{ server.paid_until ? formatDateTime(server.paid_until) : '—' }}
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
            </div>
            <EmptyState v-else :icon="Server" title="No servers" description="This user hasn't ordered a server yet." />
        </CardContent>
    </Card>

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
                            <TableCell class="min-w-48 whitespace-normal">{{ transaction.description }}</TableCell>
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
        <EmptyState v-else :icon="ReceiptText" title="No transactions yet" />
    </div>
</template>
