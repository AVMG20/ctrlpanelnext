<script setup lang="ts">
import { Coins, Package, Server, Users } from '@lucide/vue';
import { computed } from 'vue';

import PageHeader from '@/components/PageHeader.vue';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';

defineOptions({ layout: AdminLayout });

const props = defineProps<{ stats: { users: number; servers: number; products: number; revenue_formatted: string } }>();

const cards = computed(() => [
    { title: 'Users', value: String(props.stats.users), icon: Users },
    { title: 'Servers', value: String(props.stats.servers), icon: Server },
    { title: 'Products', value: String(props.stats.products), icon: Package },
    { title: 'Revenue', value: props.stats.revenue_formatted, icon: Coins },
]);
</script>

<template>
    <PageHeader title="Overview" description="A snapshot of your hosting business." />

    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Card v-for="card in cards" :key="card.title" class="gap-2">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle class="text-sm font-medium text-muted-foreground">{{ card.title }}</CardTitle>
                <component :is="card.icon" class="size-4 text-primary" />
            </CardHeader>
            <CardContent>
                <p class="font-heading text-2xl font-semibold tabular-nums">{{ card.value }}</p>
            </CardContent>
        </Card>
    </div>
</template>
