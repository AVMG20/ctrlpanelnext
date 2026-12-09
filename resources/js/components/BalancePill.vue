<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { Coins } from '@lucide/vue';
import { computed } from 'vue';

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);
const label = computed(() => `Balance: ${user.value?.balance_formatted} credits`);
</script>

<template>
    <Link
        v-if="user"
        href="/billing"
        :aria-label="label"
        :title="label"
        class="inline-flex h-8 items-center gap-1.5 rounded-full border border-primary/30 bg-primary/10 px-3 text-sm font-medium text-foreground tabular-nums transition-colors hover:bg-primary/15"
    >
        <Coins class="size-4 text-primary" aria-hidden="true" />
        <span>{{ user.balance_formatted }}</span>
    </Link>
</template>
