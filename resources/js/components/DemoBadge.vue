<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { FlaskConical } from '@lucide/vue';

const page = usePage();
</script>

<template>
    <span
        v-if="page.props.demo"
        title="This is a public demo. Everything you change is reset daily."
        class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-sm border-2 border-dashed px-2.5 text-xs font-medium text-muted-foreground"
    >
        <FlaskConical class="size-3.5" aria-hidden="true" />
        <span>Demo<span class="hidden sm:inline"> · resets daily</span></span>
    </span>
</template>
