<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { BellOff, CheckCheck } from '@lucide/vue';
import { computed } from 'vue';

import EmptyState from '@/components/EmptyState.vue';
import NotificationItem from '@/components/NotificationItem.vue';
import PageHeader from '@/components/PageHeader.vue';
import PaginationLinks from '@/components/PaginationLinks.vue';
import { Button } from '@/components/ui/button';
import AppLayout from '@/layouts/AppLayout.vue';
import type { AppNotification, Paginator } from '@/types';

defineOptions({ layout: AppLayout });

const props = defineProps<{ notifications: Paginator<AppNotification> }>();

const hasUnread = computed(() => props.notifications.data.some((notification) => notification.read_at === null));

function markAllRead() {
    router.post('/notifications/reads', {}, { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Notifications" description="Updates about your servers, credits and billing.">
        <template #actions>
            <Button v-if="hasUnread" variant="outline" size="sm" @click="markAllRead">
                <CheckCheck />
                Mark all read
            </Button>
        </template>
    </PageHeader>

    <div v-if="notifications.data.length > 0" class="flex flex-col gap-4">
        <div class="flex flex-col divide-y overflow-hidden rounded-lg border bg-card p-1">
            <NotificationItem
                v-for="notification in notifications.data"
                :key="notification.id"
                :notification="notification"
            />
        </div>
        <PaginationLinks :links="notifications.links" />
    </div>
    <EmptyState
        v-else
        :icon="BellOff"
        title="No notifications yet"
        description="We'll let you know here when something happens to your servers or credits."
    />
</template>
