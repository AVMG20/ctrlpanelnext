<script setup lang="ts">
import type { Component } from 'vue';

defineProps<{ icon?: Component; title: string; description?: string }>();
</script>

<template>
    <div class="flex flex-col items-center justify-center rounded-lg border-2 border-dashed px-6 py-14 text-center">
        <component :is="icon" v-if="icon" class="mb-4 size-8 text-primary" aria-hidden="true" />
        <h3 class="text-lg font-black">{{ title }}</h3>
        <p v-if="description" class="mt-1.5 max-w-sm text-sm text-muted-foreground">{{ description }}</p>
        <div v-if="$slots.default" class="mt-5 flex flex-wrap justify-center gap-2">
            <slot />
        </div>
    </div>
</template>
