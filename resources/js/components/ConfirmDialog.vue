<script setup lang="ts">
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';

withDefaults(
    defineProps<{ title: string; description: string; confirmLabel?: string; variant?: 'destructive' | 'default' }>(),
    { confirmLabel: 'Delete', variant: 'destructive' },
);
const emit = defineEmits<{ confirm: [] }>();

/** Open state, for confirming from a menu item instead of the default slot's trigger. */
const open = defineModel<boolean>('open', { default: false });

function confirm() {
    open.value = false;
    emit('confirm');
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogTrigger v-if="$slots.default" as-child>
            <slot />
        </DialogTrigger>
        <DialogContent class="sm:max-w-md">
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
                <DialogDescription>{{ description }}</DialogDescription>
            </DialogHeader>
            <DialogFooter>
                <DialogClose as-child><Button variant="outline">Cancel</Button></DialogClose>
                <Button :variant="variant" @click="confirm">{{ confirmLabel }}</Button>
            </DialogFooter>
        </DialogContent>
    </Dialog>
</template>
