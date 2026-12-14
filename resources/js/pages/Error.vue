<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import { Button } from '@/components/ui/button';

const props = defineProps<{ error: { status: number; message: string } }>();

const title = computed(
    () =>
        ({
            402: 'Not enough credits',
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
    <div class="flex min-h-svh flex-col">
        <header class="border-b-2 bg-card">
            <div class="shell flex h-16 items-center">
                <Link href="/" aria-label="Store"><AppLogo /></Link>
            </div>
        </header>
        <main class="shell flex flex-1 flex-col justify-center gap-6 py-16">
            <p class="figure text-[clamp(6rem,16vw,14rem)] leading-none text-answer">{{ error.status }}</p>
            <h1 class="text-section font-black tracking-tight">{{ title }}</h1>
            <p class="max-w-[52ch] text-lead text-muted-foreground">{{ error.message }}</p>
            <div class="mt-4 flex flex-wrap gap-4">
                <Button variant="press" size="xl" as-child><Link href="/">Back to the store</Link></Button>
                <Button variant="press-quiet" size="xl" as-child><Link href="/dashboard">Dashboard</Link></Button>
            </div>
        </main>
    </div>
</template>
