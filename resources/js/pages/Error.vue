<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import { Button } from '@/components/ui/button';

const props = defineProps<{ error: { status: number; message: string } }>();

const title = computed(
    () =>
        ({
            403: 'Access denied',
            404: 'Page not found',
            419: 'Page expired',
            429: 'Slow down',
            500: 'Something went wrong',
            503: 'Be right back',
        })[props.error.status] ?? 'Unexpected error',
);
</script>

<template>
    <div class="relative flex min-h-svh flex-col items-center justify-center overflow-hidden px-6 text-center">
        <div class="bg-hero-gradient pointer-events-none absolute inset-0" />
        <div class="bg-grid pointer-events-none absolute inset-0" />
        <div class="relative flex flex-col items-center">
            <AppLogo :show-name="false" class="mb-10" />
            <p class="font-heading text-gradient-primary text-7xl font-bold tracking-tight tabular-nums">
                {{ error.status }}
            </p>
            <h1 class="mt-4 text-xl font-semibold">{{ title }}</h1>
            <p class="mt-2 max-w-md text-sm text-muted-foreground">{{ error.message }}</p>
            <div class="mt-8 flex gap-2">
                <Button as-child><Link href="/">Back to the store</Link></Button>
                <Button variant="outline" as-child><Link href="/dashboard">Dashboard</Link></Button>
            </div>
        </div>
    </div>
</template>
