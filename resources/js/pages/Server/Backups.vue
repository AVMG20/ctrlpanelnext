<script setup lang="ts">
import { Archive } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <EmptyState
        :icon="Archive"
        title="No backups yet"
        description="Create a backup before big changes so you can roll back with one click. Backup slots depend on your plan."
    />
</template>
