<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import ThemeToggle from '@/components/ThemeToggle.vue';
</script>

<template>
    <div class="relative flex min-h-svh flex-col items-center justify-center overflow-hidden px-4 py-12">
        <div class="bg-hero-gradient pointer-events-none absolute inset-0" />
        <div class="bg-grid pointer-events-none absolute inset-0" />
        <div class="absolute top-4 right-4"><ThemeToggle /></div>

        <div class="relative w-full max-w-sm">
            <Link href="/" class="mb-8 flex justify-center"><AppLogo /></Link>
            <div class="rounded-xl border bg-card/90 p-6 shadow-xl shadow-black/10 backdrop-blur sm:p-8">
                <slot />
            </div>
        </div>
        <AppToaster />
    </div>
</template>
