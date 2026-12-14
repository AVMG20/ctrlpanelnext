<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Pencil } from '@lucide/vue';
import { computed } from 'vue';

import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatCredits } from '@/lib/credits';

defineOptions({ layout: AdminLayout });

const props = defineProps<{ settings: Record<string, Record<string, unknown>> }>();

const descriptions: Record<string, string> = {
    branding: 'Store name, logo, favicon and theme preset.',
    store: 'HTML shown in the storefront header and footer.',
    billing: 'Grace periods, suspension and low balance rules.',
    network: 'Public host, bind address and the port range for allocations.',
    docker: 'How the panel talks to Docker on this host.',
};

const editLinks: Record<string, string> = {
    branding: '/admin/settings/branding',
    store: '/admin/settings/store',
    billing: '/admin/settings/billing',
};

const creditKeys = new Set(['low_balance_threshold']);

const groups = computed(() =>
    Object.entries(props.settings ?? {}).map(([name, values]) => ({
        name,
        title: name.charAt(0).toUpperCase() + name.slice(1),
        description: descriptions[name] ?? '',
        editUrl: editLinks[name],
        entries: Object.entries(values ?? {}).map(([key, value]) => ({
            key,
            label: key.replaceAll('_', ' '),
            value: display(key, value),
        })),
    })),
);

function display(key: string, value: unknown): string {
    if (value === null || value === undefined || value === '') {
        return '—';
    }

    if (creditKeys.has(key) && typeof value === 'number') {
        return `${formatCredits(value)} credits`;
    }

    return typeof value === 'object' ? JSON.stringify(value) : String(value);
}
</script>

<template>
    <PageHeader title="Settings" description="Configuration for your store, billing and this host." />

    <div class="grid gap-6 lg:grid-cols-2">
        <Card v-for="group in groups" :key="group.name">
            <CardHeader>
                <CardTitle>{{ group.title }}</CardTitle>
                <CardDescription>{{ group.description }}</CardDescription>
                <CardAction v-if="group.editUrl">
                    <Button variant="outline" size="sm" as-child>
                        <Link :href="group.editUrl"><Pencil /> Edit</Link>
                    </Button>
                </CardAction>
            </CardHeader>
            <CardContent>
                <dl class="divide-y text-sm">
                    <div v-for="entry in group.entries" :key="entry.key" class="flex gap-4 py-2 first:pt-0 last:pb-0">
                        <dt class="w-44 shrink-0 capitalize text-muted-foreground">{{ entry.label }}</dt>
                        <dd class="min-w-0 truncate font-mono text-xs leading-5">{{ entry.value }}</dd>
                    </div>
                </dl>
            </CardContent>
        </Card>
    </div>
</template>
