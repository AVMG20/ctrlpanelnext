<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { Eye, EyeOff, Lock, RotateCw } from '@lucide/vue';
import { computed, reactive, ref, watch } from 'vue';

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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { useServerLive } from '@/lib/server-live';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

interface Variable {
    key: string;
    label: string;
    description: string | null;
    value: string | null;
    editable: boolean;
    secret: boolean;
    required: boolean;
    choices: { value: string; label: string }[];
    reinstalls: boolean;
}

const props = defineProps<{
    server: ServerSummary;
    variables: Variable[];
    images: { label: string; image: string }[];
    image: string;
    startup_command: string | null;
    restart_required: boolean;
}>();

const live = useServerLive(props.server.uuid);
const power = computed(() => live.state.value?.state ?? null);
const isUp = computed(() => power.value === 'running' || power.value === 'starting');

const editable = computed(() => props.variables.filter((variable) => variable.editable));
const fixed = computed(() => props.variables.filter((variable) => !variable.editable));

const initial = () => ({
    environment: Object.fromEntries(editable.value.map((variable) => [variable.key, variable.value ?? ''])),
    image: props.image,
});
const form = useForm(initial());
const revealed = reactive<Record<string, boolean>>({});
const confirming = ref(false);

const reinstalling = computed(() =>
    editable.value.filter(
        (variable) => variable.reinstalls && form.environment[variable.key] !== (variable.value ?? ''),
    ),
);

function save() {
    if (reinstalling.value.length > 0 && !confirming.value) {
        confirming.value = true;
        return;
    }

    confirming.value = false;
    form.put(`/servers/${props.server.uuid}/startup`, {
        preserveScroll: true,
        onSuccess: () => form.defaults(initial()),
    });
}

function restart() {
    live.power('restart');
}

// The prompt goes once the server runs again, which is when the new settings apply...
let promptedRun: number | null | undefined;
watch(
    () => live.state.value?.started_at ?? null,
    (started) => {
        if (!props.restart_required) {
            promptedRun = undefined;
        } else if (promptedRun === undefined) {
            promptedRun = started;
        } else if (started !== null && started !== promptedRun) {
            router.reload({ only: ['restart_required'] });
        }
    },
    { immediate: true },
);
</script>

<template>
    <div class="flex flex-col gap-6">
        <div
            v-if="restart_required"
            class="flex flex-col gap-3 rounded-lg border border-info/30 bg-info/10 px-4 py-3 text-sm sm:flex-row sm:items-center sm:justify-between"
            role="status"
        >
            <p class="text-info">
                Your startup settings changed.
                {{ isUp ? 'Restart the server to apply them.' : 'They apply the next time it starts.' }}
            </p>
            <Button v-if="isUp" size="sm" variant="outline" :disabled="power === 'stopping'" @click="restart">
                <RotateCw /> Restart now
            </Button>
        </div>

        <Card v-if="startup_command">
            <CardHeader>
                <CardTitle>Startup command</CardTitle>
                <CardDescription>What the server runs when it starts, with your settings filled in.</CardDescription>
            </CardHeader>
            <CardContent>
                <code class="block rounded-md border bg-muted/40 px-3 py-2 font-mono text-xs break-all">{{
                    startup_command
                }}</code>
            </CardContent>
        </Card>

        <form @submit.prevent="save">
            <Card>
                <CardHeader>
                    <CardTitle>Settings</CardTitle>
                    <CardDescription>Changes apply the next time the server starts.</CardDescription>
                </CardHeader>
                <CardContent class="grid gap-x-6 gap-y-5 md:grid-cols-2">
                    <div v-if="images.length > 1" class="grid content-start gap-2">
                        <Label for="image">Docker image</Label>
                        <Select v-model="form.image">
                            <SelectTrigger id="image" class="w-full"><SelectValue /></SelectTrigger>
                            <SelectContent>
                                <SelectItem v-for="entry in images" :key="entry.image" :value="entry.image">
                                    {{ entry.label }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                        <p class="font-mono text-xs break-all text-muted-foreground">{{ form.image }}</p>
                        <InputError :message="form.errors.image" />
                    </div>

                    <div v-for="variable in editable" :key="variable.key" class="grid content-start gap-2">
                        <Label :for="`env-${variable.key}`">
                            {{ variable.label }}
                            <span v-if="!variable.required" class="font-normal text-muted-foreground">(optional)</span>
                        </Label>
                        <Select v-if="variable.choices.length > 0" v-model="form.environment[variable.key]">
                            <SelectTrigger :id="`env-${variable.key}`" class="w-full"><SelectValue /></SelectTrigger>
                            <SelectContent>
                                <SelectItem
                                    v-for="choice in variable.choices"
                                    :key="choice.value"
                                    :value="choice.value"
                                >
                                    {{ choice.label }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                        <div v-else-if="variable.secret" class="relative">
                            <Input
                                :id="`env-${variable.key}`"
                                v-model="form.environment[variable.key]"
                                :type="revealed[variable.key] ? 'text' : 'password'"
                                autocomplete="off"
                                class="pr-10 font-mono"
                            />
                            <button
                                type="button"
                                class="absolute inset-y-0 right-0 flex w-10 items-center justify-center text-muted-foreground transition-colors hover:text-foreground"
                                :aria-label="revealed[variable.key] ? 'Hide' : 'Show'"
                                @click="revealed[variable.key] = !revealed[variable.key]"
                            >
                                <EyeOff v-if="revealed[variable.key]" class="size-4" />
                                <Eye v-else class="size-4" />
                            </button>
                        </div>
                        <Input
                            v-else
                            :id="`env-${variable.key}`"
                            v-model="form.environment[variable.key]"
                            autocomplete="off"
                            spellcheck="false"
                        />
                        <p v-if="variable.description" class="text-xs text-muted-foreground">
                            {{ variable.description }}
                        </p>
                        <p v-if="variable.reinstalls" class="text-xs text-warning">
                            Changing this reinstalls the server. Your files are kept.
                        </p>
                        <InputError :message="form.errors[`environment.${variable.key}` as keyof typeof form.errors]" />
                    </div>

                    <p
                        v-if="editable.length === 0 && images.length <= 1"
                        class="text-sm text-muted-foreground md:col-span-2"
                    >
                        This game has nothing you can change here.
                    </p>
                </CardContent>
                <CardFooter class="justify-end gap-2 border-t pt-6">
                    <Button
                        type="button"
                        variant="ghost"
                        :disabled="!form.isDirty || form.processing"
                        @click="form.reset()"
                    >
                        Discard
                    </Button>
                    <Button type="submit" :disabled="!form.isDirty || form.processing">Save changes</Button>
                </CardFooter>
            </Card>
        </form>

        <Card v-if="fixed.length > 0">
            <CardHeader>
                <CardTitle>Set by your plan</CardTitle>
                <CardDescription>Chosen when the server was ordered or managed by the panel.</CardDescription>
            </CardHeader>
            <CardContent>
                <dl class="grid gap-x-6 gap-y-4 sm:grid-cols-2">
                    <div v-for="variable in fixed" :key="variable.key" class="flex min-w-0 flex-col gap-1">
                        <dt class="flex items-center gap-1.5 text-xs text-muted-foreground">
                            <Lock class="size-3" aria-hidden="true" /> {{ variable.label }}
                        </dt>
                        <dd class="truncate font-mono text-sm" :title="variable.value ?? undefined">
                            {{
                                variable.value === null
                                    ? '••••••'
                                    : (variable.choices.find((choice) => choice.value === variable.value)?.label ??
                                      (variable.value || '—'))
                            }}
                        </dd>
                    </div>
                </dl>
            </CardContent>
        </Card>

        <Dialog v-model:open="confirming">
            <DialogContent class="sm:max-w-md">
                <DialogHeader>
                    <DialogTitle>Reinstall the server?</DialogTitle>
                    <DialogDescription>
                        Changing {{ reinstalling.map((variable) => variable.label).join(' and ') }} reinstalls the
                        server. Your files are kept, but the server stops while it reinstalls.
                    </DialogDescription>
                </DialogHeader>
                <DialogFooter>
                    <DialogClose as-child><Button variant="outline">Cancel</Button></DialogClose>
                    <Button @click="save">Save and reinstall</Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    </div>
</template>
