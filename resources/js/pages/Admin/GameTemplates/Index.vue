<script setup lang="ts">
import { Gamepad2 } from '@lucide/vue';

import AdminTable from '@/components/AdminTable.vue';
import PageHeader from '@/components/PageHeader.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminColumn } from '@/types';

defineOptions({ layout: AdminLayout });

defineProps<{ game_templates: Record<string, unknown>[] }>();

const columns: AdminColumn[] = [
    { key: 'name', label: 'Name' },
    { key: 'slug', label: 'Slug' },
    { key: 'docker_image', label: 'Image' },
];
</script>

<template>
    <PageHeader title="Game templates" description="Docker images, startup commands and variables for each game." />

    <AdminTable
        :rows="game_templates"
        :columns="columns"
        :empty-icon="Gamepad2"
        empty-title="No game templates yet"
        empty-description="A template describes how to install and run a game server."
    />
</template>
