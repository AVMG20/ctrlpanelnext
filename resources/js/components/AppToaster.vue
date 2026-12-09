<script setup lang="ts">
import { Toaster } from '@/components/ui/sonner';
import { useAppearance } from '@/lib/appearance';

const { appearance } = useAppearance();
</script>

<template>
    <Toaster position="bottom-right" rich-colors close-button :theme="appearance" />
</template>
