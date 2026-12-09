<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ChevronRight, ServerOff } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import ServerStatusBadge from '@/components/ServerStatusBadge.vue';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AppLayout from '@/layouts/AppLayout.vue';
import { formatCpu, formatMemory } from '@/lib/credits';
import type { ServerSummary } from '@/types';

defineOptions({ layout: AppLayout });

defineProps<{ servers: ServerSummary[] }>();
</script>

<template>
    <PageHeader title="Servers" description="Every game server on your account.">
        <template #actions>
            <Button as-child><Link href="/">New server</Link></Button>
        </template>
    </PageHeader>

    <div v-if="servers.length > 0" class="overflow-hidden rounded-lg border bg-card">
        <Table>
            <TableHeader>
                <TableRow>
                    <TableHead>Name</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="hidden md:table-cell">Plan</TableHead>
                    <TableHead class="hidden lg:table-cell">Resources</TableHead>
                    <TableHead class="w-8" />
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="server in servers" :key="server.uuid" class="cursor-pointer">
                    <TableCell>
                        <Link :href="`/servers/${server.uuid}`" class="font-medium hover:text-primary">{{
                            server.name
                        }}</Link>
                        <p class="text-xs text-muted-foreground">{{ server.game }}</p>
                    </TableCell>
                    <TableCell><ServerStatusBadge :status="server.status" /></TableCell>
                    <TableCell class="hidden md:table-cell">{{ server.product }}</TableCell>
                    <TableCell class="hidden text-muted-foreground tabular-nums lg:table-cell">
                        {{ formatMemory(server.memory_mb) }} · {{ formatCpu(server.cpu_percent) }} ·
                        {{ formatMemory(server.disk_mb) }}
                    </TableCell>
                    <TableCell>
                        <Link :href="`/servers/${server.uuid}`" :aria-label="`Open ${server.name}`">
                            <ChevronRight class="size-4 text-muted-foreground" />
                        </Link>
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </div>
    <EmptyState
        v-else
        :icon="ServerOff"
        title="No servers yet"
        description="Servers you order from the store show up here, with their console, files and backups."
    >
        <Button as-child><Link href="/">Browse the store</Link></Button>
    </EmptyState>
</template>
