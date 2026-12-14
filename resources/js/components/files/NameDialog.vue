<script setup lang="ts">
import { nextTick, ref, watch } from 'vue';

import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

/** Asks for a file or folder name: new file, new folder, or rename. */
const props = defineProps<{
    title: string;
    description: string;
    label: string;
    submitLabel: string;
    initial?: string;
    busy?: boolean;
}>();
const emit = defineEmits<{ submit: [name: string] }>();
const open = defineModel<boolean>('open', { default: false });

const name = ref('');
const input = ref<InstanceType<typeof Input> | null>(null);

watch(open, async (isOpen) => {
    if (!isOpen) {
        return;
    }

    name.value = props.initial ?? '';
    await nextTick();

    const element = (input.value?.$el as HTMLInputElement | undefined) ?? null;
    element?.focus();

    const dot = name.value.lastIndexOf('.');
    element?.setSelectionRange(0, dot > 0 ? dot : name.value.length);
});

function submit() {
    const value = name.value.trim();

    if (value !== '' && value !== props.initial) {
        emit('submit', value);
    }
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="sm:max-w-md">
            <form class="grid gap-5" @submit.prevent="submit">
                <DialogHeader>
                    <DialogTitle>{{ title }}</DialogTitle>
                    <DialogDescription>{{ description }}</DialogDescription>
                </DialogHeader>
                <div class="grid content-start gap-2">
                    <Label for="file-name">{{ label }}</Label>
                    <Input
                        id="file-name"
                        ref="input"
                        v-model="name"
                        autocomplete="off"
                        spellcheck="false"
                        class="font-mono"
                    />
                </div>
                <DialogFooter>
                    <DialogClose as-child><Button type="button" variant="outline">Cancel</Button></DialogClose>
                    <Button type="submit" :disabled="busy || name.trim() === '' || name.trim() === initial">
                        {{ submitLabel }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
