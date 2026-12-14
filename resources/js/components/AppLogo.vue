<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import { cn } from '@/lib/utils';

const props = withDefaults(defineProps<{ showName?: boolean; class?: string }>(), { showName: true, class: '' });

const page = usePage();
const branding = computed(() => page.props.branding);
const storeName = computed(() => branding.value?.store_name ?? page.props.name ?? 'CtrlPanel');
</script>

<template>
    <span :class="cn('flex items-center gap-2.5', props.class)">
        <img v-if="branding?.logo_url" :src="branding.logo_url" :alt="storeName" class="h-8 w-auto" />
        <template v-else>
            <img v-if="branding?.icon_url" :src="branding.icon_url" alt="" class="size-8 rounded-md" />
            <span
                v-else
                class="flex size-8 items-center justify-center rounded-md border-2 border-foreground bg-primary text-primary-foreground"
            >
                <svg viewBox="0 0 32 32" fill="none" class="size-5" aria-hidden="true">
                    <path
                        d="M10 11.5 16 8l6 3.5v9L16 24l-6-3.5v-9Z M10 11.5l6 3.5 6-3.5M16 15v9"
                        stroke="currentColor"
                        stroke-width="2.4"
                        stroke-linejoin="round"
                    />
                </svg>
            </span>
            <span v-if="showName" class="font-display text-lg leading-none uppercase">{{ storeName }}</span>
        </template>
    </span>
</template>
