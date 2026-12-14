<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

import type { PaginatorLink } from '@/types';

defineProps<{ links: PaginatorLink[] }>();

function label(text: string) {
    return text.replace('&laquo;', '«').replace('&raquo;', '»');
}
</script>

<template>
    <nav v-if="links.length > 3" class="flex flex-wrap items-center justify-center gap-1" aria-label="Pagination">
        <template v-for="(link, index) in links" :key="index">
            <Link
                v-if="link.url"
                :href="link.url"
                preserve-scroll
                :aria-current="link.active ? 'page' : undefined"
                :class="[
                    'inline-flex h-8 min-w-8 items-center justify-center rounded-md border px-2.5 text-sm tabular-nums transition-colors focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none',
                    link.active
                        ? 'border-border bg-card font-semibold text-foreground'
                        : 'border-transparent text-muted-foreground hover:bg-muted hover:text-foreground',
                ]"
            >
                {{ label(link.label) }}
            </Link>
            <span
                v-else
                class="inline-flex h-8 min-w-8 items-center justify-center px-2 text-sm text-muted-foreground/50"
            >
                {{ label(link.label) }}
            </span>
        </template>
    </nav>
</template>
