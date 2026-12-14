<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

defineProps<{ href: string }>();
</script>

<!-- The primary link of a table row: its overlay makes the whole row clickable, so other controls in the row need `relative z-10`. -->
<template>
    <Link
        :href="href"
        class="font-medium outline-none after:absolute after:inset-0 focus-visible:after:ring-2 focus-visible:after:ring-ring/60 focus-visible:after:ring-inset"
    >
        <slot />
    </Link>
</template>
