<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import InputError from '@/components/InputError.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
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
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { formatDateTime } from '@/lib/dates';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

const props = defineProps<{
    server: ServerSummary;
    cancellation: { refund_formatted: string; paid_until: string | null; previewed_at: string } | null;
}>();

const base = computed(() => `/servers/${props.server.uuid}`);
const ended = computed(() => props.cancellation === null);

const rename = useForm({ name: props.server.name });

function saveName() {
    rename.put(`${base.value}/settings`, {
        preserveScroll: true,
        onSuccess: () => rename.defaults({ name: rename.name }),
    });
}

const reinstalling = ref(false);
const keep = ref<'keep' | 'wipe'>('keep');
const reinstall = useForm({ keep_data: true });

function confirmReinstall() {
    reinstall
        .transform(() => ({ keep_data: keep.value === 'keep' }))
        .post(`${base.value}/reinstalls`, {
            preserveScroll: true,
            onSuccess: () => (reinstalling.value = false),
        });
}

const cancelling = ref(false);
const cancelProcessing = ref(false);

function confirmCancel() {
    cancelProcessing.value = true;
    router.post(
        `/billing/servers/${props.server.uuid}/cancellation`,
        { previewed_at: props.cancellation?.previewed_at },
        {
            preserveScroll: true,
            onSuccess: () => (cancelling.value = false),
            onFinish: () => (cancelProcessing.value = false),
        },
    );
}
</script>

<template>
    <div class="flex max-w-3xl flex-col gap-6">
        <form @submit.prevent="saveName">
            <Card>
                <CardHeader>
                    <CardTitle>Name</CardTitle>
                    <CardDescription>How the server is listed in your panel and billing history.</CardDescription>
                </CardHeader>
                <CardContent class="grid gap-2">
                    <Label for="name">Server name</Label>
                    <Input id="name" v-model="rename.name" maxlength="64" autocomplete="off" />
                    <InputError :message="rename.errors.name" />
                </CardContent>
                <CardFooter class="justify-end border-t pt-6">
                    <Button type="submit" :disabled="!rename.isDirty || rename.processing">Rename</Button>
                </CardFooter>
            </Card>
        </form>

        <Card>
            <CardHeader>
                <CardTitle>Reinstall</CardTitle>
                <CardDescription>
                    Runs the game's install again, for example after a broken update. Keep your files or start from
                    scratch.
                </CardDescription>
            </CardHeader>
            <CardFooter class="justify-end">
                <Button variant="outline" :disabled="ended" @click="reinstalling = true">Reinstall…</Button>
            </CardFooter>
        </Card>

        <Card class="border-destructive/40">
            <CardHeader>
                <CardTitle>Cancel server</CardTitle>
                <CardDescription v-if="cancellation">
                    Stops the server for good and deletes its files and backups. Unused prepaid time is refunded:
                    <span class="font-semibold text-foreground tabular-nums">{{ cancellation.refund_formatted }}</span>
                    credits right now.
                </CardDescription>
                <CardDescription v-else>This server has already ended.</CardDescription>
            </CardHeader>
            <CardFooter v-if="cancellation" class="justify-end">
                <Button variant="destructive" @click="cancelling = true">Cancel server…</Button>
            </CardFooter>
        </Card>

        <Dialog v-model:open="reinstalling">
            <DialogContent class="sm:max-w-md">
                <DialogHeader>
                    <DialogTitle>Reinstall {{ server.name }}?</DialogTitle>
                    <DialogDescription>The server stops while it reinstalls.</DialogDescription>
                </DialogHeader>
                <RadioGroup v-model="keep" class="gap-2">
                    <Label
                        for="keep"
                        class="flex cursor-pointer items-start gap-3 rounded-md border p-3 font-normal transition-colors hover:bg-muted/50 has-[[data-state=checked]]:border-primary/60"
                    >
                        <RadioGroupItem id="keep" value="keep" class="mt-0.5" />
                        <span class="flex flex-col gap-0.5">
                            <span class="font-medium">Keep my files</span>
                            <span class="text-xs text-muted-foreground">Worlds, configs, and plugins stay.</span>
                        </span>
                    </Label>
                    <Label
                        for="wipe"
                        class="flex cursor-pointer items-start gap-3 rounded-md border p-3 font-normal transition-colors hover:bg-muted/50 has-[[data-state=checked]]:border-destructive/60"
                    >
                        <RadioGroupItem id="wipe" value="wipe" class="mt-0.5" />
                        <span class="flex flex-col gap-0.5">
                            <span class="font-medium">Wipe everything</span>
                            <span class="text-xs text-muted-foreground">
                                Deletes every file first. Backups are kept.
                            </span>
                        </span>
                    </Label>
                </RadioGroup>
                <DialogFooter>
                    <DialogClose as-child><Button variant="outline">Cancel</Button></DialogClose>
                    <Button
                        :variant="keep === 'wipe' ? 'destructive' : 'default'"
                        :disabled="reinstall.processing"
                        @click="confirmReinstall"
                    >
                        {{ keep === 'wipe' ? 'Wipe and reinstall' : 'Reinstall' }}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>

        <Dialog v-model:open="cancelling">
            <DialogContent class="sm:max-w-md">
                <DialogHeader>
                    <DialogTitle>Cancel {{ server.name }}?</DialogTitle>
                    <DialogDescription>
                        The server stops now, and its files and backups are deleted. This can't be undone.
                        <template v-if="cancellation">
                            You get
                            <span class="font-semibold text-foreground tabular-nums">{{
                                cancellation.refund_formatted
                            }}</span>
                            credits back<template v-if="cancellation.paid_until">
                                for the time prepaid until {{ formatDateTime(cancellation.paid_until) }}</template
                            >.
                        </template>
                    </DialogDescription>
                </DialogHeader>
                <DialogFooter>
                    <DialogClose as-child><Button variant="outline">Keep server</Button></DialogClose>
                    <Button variant="destructive" :disabled="cancelProcessing" @click="confirmCancel">
                        Cancel server
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    </div>
</template>
