<script setup lang="ts">
import { FolderOpen } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <EmptyState
        :icon="FolderOpen"
        title="No files to show yet"
        description="The file manager lets you browse, edit and upload server files once the server has been installed."
    />
</template>
