<script setup lang="ts">
import { Rocket } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <EmptyState
        :icon="Rocket"
        title="Startup configuration"
        description="Choose the server software, version and other startup variables for this game here."
    />
</template>
