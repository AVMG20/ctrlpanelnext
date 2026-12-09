<script setup lang="ts">
import { cn } from '@/lib/utils';

defineProps<{ html: string | null | undefined; class?: string }>();
</script>

<template>
    <!-- Only ever given HTML the server sanitized when it was saved (see store::html::sanitize)... -->
    <div v-if="html" :class="cn('store-content', $props.class)" v-html="html" />
</template>
