<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import AppLogo from '@/components/AppLogo.vue';
import AppToaster from '@/components/AppToaster.vue';
import ThemeToggle from '@/components/ThemeToggle.vue';

const page = usePage();
const storeName = computed(() => page.props.branding?.store_name ?? page.props.name);
</script>

<template>
    <div class="flex min-h-svh flex-col">
        <header class="border-b-2 bg-card">
            <div class="shell flex h-16 items-center justify-between">
                <Link href="/" :aria-label="`${storeName} store`"><AppLogo /></Link>
                <ThemeToggle />
            </div>
        </header>

        <main class="shell flex flex-1 items-center justify-center py-16">
            <div class="w-full max-w-md rounded-lg border-2 bg-card p-6 sm:p-10">
                <slot />
            </div>
        </main>
        <AppToaster />
    </div>
</template>
