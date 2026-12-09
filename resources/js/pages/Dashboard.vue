<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { Activity, Coins, Rocket, Server, TrendingUp } from '@lucide/vue';
import { computed } from 'vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });

const props = defineProps<{
    stats: { servers: number; active_servers: number; balance_formatted: string; monthly_spend_formatted: string };
}>();

const page = usePage();
const firstName = computed(() => page.props.auth?.user?.name.split(' ')[0] ?? 'there');

const cards = computed(() => [
    { title: 'Servers', value: String(props.stats.servers), hint: 'Total on your account', icon: Server },
    { title: 'Online', value: String(props.stats.active_servers), hint: 'Active right now', icon: Activity },
    { title: 'Balance', value: props.stats.balance_formatted, hint: 'Credits available', icon: Coins },
    {
        title: 'Monthly spend',
        value: props.stats.monthly_spend_formatted,
        hint: 'Credits per month at current usage',
        icon: TrendingUp,
    },
]);
</script>

<template>
    <PageHeader :title="`Welcome back, ${firstName}`" description="Here's what's happening with your servers.">
        <template #actions>
            <Button as-child><Link href="/">Order a server</Link></Button>
        </template>
    </PageHeader>

    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Card v-for="card in cards" :key="card.title" class="gap-2">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle class="text-sm font-medium text-muted-foreground">{{ card.title }}</CardTitle>
                <component :is="card.icon" class="size-4 text-primary" />
            </CardHeader>
            <CardContent>
                <p class="font-heading text-2xl font-semibold tabular-nums">{{ card.value }}</p>
                <p class="mt-1 text-xs text-muted-foreground">{{ card.hint }}</p>
            </CardContent>
        </Card>
    </div>

    <EmptyState
        v-if="stats.servers === 0"
        :icon="Rocket"
        title="You don't have any servers yet"
        description="Pick a plan from the store and your first server will be ready in a few minutes."
    >
        <Button as-child><Link href="/">Browse the store</Link></Button>
        <Button variant="outline" as-child><Link href="/billing">Add credits</Link></Button>
    </EmptyState>
    <Card v-else>
        <CardHeader><CardTitle>Your servers</CardTitle></CardHeader>
        <CardContent class="flex items-center justify-between gap-4 text-sm text-muted-foreground">
            <span>Manage consoles, files and backups for each server.</span>
            <Button variant="outline" size="sm" as-child><Link href="/servers">View servers</Link></Button>
        </CardContent>
    </Card>
</template>
