<script setup lang="ts">
import { Settings } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <EmptyState
        :icon="Settings"
        title="Server settings"
        description="Rename your server, reinstall it, or cancel it from this page."
    />
</template>
