<script setup lang="ts">
import { Network } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <EmptyState
        :icon="Network"
        title="Network allocations"
        description="Your server's IP address and ports will be listed here, including any extra ports from add-ons."
    />
</template>
