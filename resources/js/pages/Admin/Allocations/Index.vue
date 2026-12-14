<script setup lang="ts">
import { Form, Link, router } from '@inertiajs/vue3';
import { Network, Trash2 } from '@lucide/vue';
import { ref } from 'vue';

import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { DataTableColumn } from '@/types';

defineOptions({ layout: AdminLayout });

interface AllocationRow {
    id: number;
    ip: string;
    port: number;
    is_primary: boolean;
    server: { uuid: string; name: string } | null;
}

defineProps<{
    allocations: AllocationRow[];
    network: { bind_ip: string; public_host: string; port_range_start: number; port_range_end: number };
}>();

const columns: DataTableColumn<AllocationRow>[] = [
    { key: 'address', label: 'Address', sort: (allocation) => `${allocation.ip}:${allocation.port}` },
    { key: 'server', label: 'Server', grow: true, sort: (allocation) => allocation.server?.name ?? null },
    { key: 'primary', label: 'Primary', srOnly: true, align: 'end' },
    { key: 'actions', label: 'Actions', srOnly: true, align: 'end' },
];

const assignment = ref('all');

function matches(allocation: AllocationRow, query: string) {
    return [`${allocation.ip}:${allocation.port}`, allocation.server?.name ?? ''].some((text) =>
        text.toLowerCase().includes(query),
    );
}

function remove(allocation: AllocationRow) {
    router.delete(`/admin/allocations/${allocation.id}`, { preserveScroll: true });
}

function filter(allocation: AllocationRow) {
    return assignment.value === 'all' || (allocation.server !== null) === (assignment.value === 'assigned');
}
</script>

<template>
    <PageHeader title="Allocations" description="Host IP and port pairs available to game servers." />

    <div class="grid gap-6 lg:grid-cols-2">
        <Card>
            <CardHeader>
                <CardTitle>Add ports</CardTitle>
                <CardDescription>Adds every port in the range. Ports that already exist are skipped.</CardDescription>
            </CardHeader>
            <CardContent>
                <Form
                    v-slot="{ errors, processing }"
                    action="/admin/allocations"
                    method="post"
                    reset-on-success
                    class="grid gap-4 sm:grid-cols-3"
                    :options="{ preserveScroll: true }"
                >
                    <div class="grid gap-2">
                        <Label for="ip">IP</Label>
                        <Input id="ip" name="ip" :default-value="network.bind_ip" required />
                        <InputError :message="errors.ip" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="start">First port</Label>
                        <Input id="start" name="start" type="number" min="1024" max="65535" required />
                        <InputError :message="errors.start" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="end">Last port</Label>
                        <Input id="end" name="end" type="number" min="1024" max="65535" required />
                        <InputError :message="errors.end" />
                    </div>
                    <div class="sm:col-span-3">
                        <Button type="submit" :disabled="processing">Add ports</Button>
                    </div>
                </Form>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Network</CardTitle>
                <CardDescription>
                    New ports bind to this address; customers connect to the public host. Existing ports keep their
                    address.
                </CardDescription>
            </CardHeader>
            <CardContent>
                <Form
                    v-slot="{ errors, processing }"
                    action="/admin/allocations/network"
                    method="put"
                    class="grid gap-4 sm:grid-cols-2"
                    :options="{ preserveScroll: true }"
                >
                    <div class="grid gap-2">
                        <Label for="bind_ip">Bind IP</Label>
                        <Input id="bind_ip" name="bind_ip" :default-value="network.bind_ip" required />
                        <InputError :message="errors.bind_ip" />
                    </div>
                    <div class="grid gap-2">
                        <Label for="public_host">Public host</Label>
                        <Input id="public_host" name="public_host" :default-value="network.public_host" required />
                        <InputError :message="errors.public_host" />
                    </div>
                    <div class="sm:col-span-2">
                        <Button type="submit" variant="outline" :disabled="processing">Save network</Button>
                    </div>
                </Form>
            </CardContent>
        </Card>
    </div>

    <DataTable
        :rows="allocations"
        :columns="columns"
        :row-key="(allocation) => allocation.id"
        :noun="['allocation', 'allocations']"
        :matches="matches"
        search-placeholder="Search ports or servers"
        :filter="filter"
        :filters-active="assignment !== 'all'"
        @clear="assignment = 'all'"
    >
        <template #filters>
            <Select v-model="assignment">
                <SelectTrigger size="sm" class="w-32" aria-label="Assignment">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="all">All ports</SelectItem>
                    <SelectItem value="assigned">Assigned</SelectItem>
                    <SelectItem value="free">Free</SelectItem>
                </SelectContent>
            </Select>
        </template>

        <template #cell-address="{ row: allocation }">
            <span class="font-mono text-sm tabular-nums">
                <span class="text-muted-foreground">{{ allocation.ip }}:</span>{{ allocation.port }}
            </span>
        </template>
        <template #cell-server="{ row: allocation }">
            <Link
                v-if="allocation.server"
                :href="`/servers/${allocation.server.uuid}`"
                class="font-medium hover:underline"
            >
                {{ allocation.server.name }}
            </Link>
            <span v-else class="text-muted-foreground">Free</span>
        </template>
        <template #cell-primary="{ row: allocation }">
            <Badge v-if="allocation.is_primary" variant="secondary">Primary</Badge>
        </template>
        <template #cell-actions="{ row: allocation }">
            <div class="flex justify-end">
                <Button
                    v-if="!allocation.server"
                    size="icon-sm"
                    variant="ghost"
                    :aria-label="`Remove port ${allocation.port}`"
                    @click="remove(allocation)"
                >
                    <Trash2 />
                </Button>
            </div>
        </template>

        <template #empty>
            <EmptyState
                :icon="Network"
                title="No allocations yet"
                description="Add a port range above to let servers be created."
            />
        </template>
    </DataTable>
</template>
