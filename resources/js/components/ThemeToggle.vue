<script setup lang="ts">
import { Moon, Sun } from '@lucide/vue';

import { Button } from '@/components/ui/button';
import { useAppearance } from '@/lib/appearance';

const { appearance, toggleAppearance } = useAppearance();
</script>

<template>
    <Button
        variant="ghost"
        size="icon-sm"
        :aria-label="`Switch to ${appearance === 'dark' ? 'light' : 'dark'} mode`"
        @click="toggleAppearance"
    >
        <Sun v-if="appearance === 'dark'" />
        <Moon v-else />
    </Button>
</template>
