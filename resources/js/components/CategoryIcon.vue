<script setup lang="ts">
import { computed } from 'vue';

import { categoryIcon, isIconImage } from '@/lib/category-icons';
import { cn } from '@/lib/utils';

const props = defineProps<{ icon: string | null; class?: string }>();

const image = computed(() => (isIconImage(props.icon) ? props.icon : null));
const icon = computed(() => categoryIcon(props.icon));
</script>

<template>
    <img v-if="image" :src="image" alt="" :class="cn('size-12 rounded-lg object-cover', props.class)" />
    <span
        v-else
        :class="cn('flex size-12 items-center justify-center rounded-lg bg-primary/10 text-primary', props.class)"
    >
        <component :is="icon" class="size-1/2" />
    </span>
</template>
