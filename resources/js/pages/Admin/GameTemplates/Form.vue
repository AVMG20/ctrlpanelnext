<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { Plus, Trash2 } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import AdminLayout from '@/layouts/AdminLayout.vue';

defineOptions({ layout: AdminLayout });

type Protocol = 'tcp' | 'udp' | 'tcp_udp';

interface Variable {
    key: string;
    label: string;
    description: string | null;
    default: string | null;
    user_editable: boolean;
    rules: string | null;
    choices: { value: string; label: string }[];
    secret: boolean;
    order_option: {
        required: boolean;
        display: 'select' | 'radio' | 'toggle';
        label: string | null;
        hint: string | null;
    } | null;
}

interface Template {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    docker_image: string;
    docker_images: { label: string; image: string }[];
    startup_command: string | null;
    stop_command: string;
    ready_pattern: string | null;
    variables: Variable[];
    port_env: string | null;
    container_port: number | null;
    protocol: Protocol;
    data_path: string;
    run_as_root: boolean;
    capabilities: string[];
    read_only_rootfs: boolean;
    console_exec: string | null;
    source: string | null;
    notes: string | null;
    is_active: boolean;
}

const props = defineProps<{ game_template: Template | null; capabilities: string[] }>();

const template = props.game_template;

const form = useForm({
    name: template?.name ?? '',
    slug: template?.slug ?? '',
    description: template?.description ?? '',
    docker_image: template?.docker_image ?? '',
    docker_images: template?.docker_images.map((image) => ({ ...image })) ?? [],
    startup_command: template?.startup_command ?? '',
    stop_command: template?.stop_command ?? 'stop',
    ready_pattern: template?.ready_pattern ?? '',
    variables:
        template?.variables.map((variable) => ({
            ...variable,
            description: variable.description ?? '',
            default: variable.default ?? '',
            rules: variable.rules ?? '',
        })) ?? [],
    port_env: template?.port_env ?? '',
    container_port: (template?.container_port ?? '') as number | string,
    protocol: template?.protocol ?? ('tcp' as Protocol),
    data_path: template?.data_path ?? '/data',
    run_as_root: template?.run_as_root ?? false,
    capabilities: [...(template?.capabilities ?? [])],
    read_only_rootfs: template?.read_only_rootfs ?? false,
    console_exec: template?.console_exec ?? '',
    source: template?.source ?? '',
    notes: template?.notes ?? '',
    is_active: template?.is_active ?? true,
});

const errors = form.errors as Record<string, string | undefined>;

function placeholder(name: string): string {
    return `{{${name}}}`;
}

function blankToNull(value: string): string | null {
    return value.trim() === '' ? null : value;
}

function submit() {
    form.transform((data) => ({
        ...data,
        description: blankToNull(data.description),
        startup_command: blankToNull(data.startup_command),
        ready_pattern: blankToNull(data.ready_pattern),
        port_env: blankToNull(data.port_env),
        console_exec: blankToNull(data.console_exec),
        source: blankToNull(data.source),
        notes: blankToNull(data.notes),
        container_port: String(data.container_port) === '' ? null : Number(data.container_port),
        variables: data.variables.map((variable) => ({
            ...variable,
            description: blankToNull(variable.description),
            rules: blankToNull(variable.rules),
        })),
    }));

    if (template) {
        form.put(`/admin/game-templates/${template.id}`);
    } else {
        form.post('/admin/game-templates');
    }
}

function toggleCapability(capability: string, enabled: boolean | 'indeterminate') {
    form.capabilities =
        enabled === true
            ? [...form.capabilities, capability]
            : form.capabilities.filter((existing) => existing !== capability);
}

function addVariable() {
    form.variables.push({
        key: '',
        label: '',
        description: '',
        default: '',
        user_editable: false,
        rules: '',
        choices: [],
        secret: false,
        order_option: null,
    });
}
</script>

<template>
    <PageHeader
        :title="template ? `Edit ${template.name}` : 'New game template'"
        description="Templates are data: the image, how it starts and stops, and the variables customers may change."
    />

    <form class="flex flex-col gap-6" @submit.prevent="submit">
        <Card>
            <CardHeader>
                <CardTitle>Game</CardTitle>
            </CardHeader>
            <CardContent class="grid gap-4 md:grid-cols-2">
                <div class="grid gap-2">
                    <Label for="name">Name</Label>
                    <Input id="name" v-model="form.name" required />
                    <InputError :message="errors.name" />
                </div>
                <div class="grid gap-2">
                    <Label for="slug">Slug</Label>
                    <Input id="slug" v-model="form.slug" required />
                    <InputError :message="errors.slug" />
                </div>
                <div class="grid gap-2 md:col-span-2">
                    <Label for="description">Description</Label>
                    <Textarea id="description" v-model="form.description" rows="2" />
                    <InputError :message="errors.description" />
                </div>
                <div class="grid gap-2 md:col-span-2">
                    <Label for="source">Image documentation</Label>
                    <Input id="source" v-model="form.source" type="url" />
                    <InputError :message="errors.source" />
                </div>
                <Label class="flex items-center gap-2 font-normal">
                    <Checkbox :model-value="form.is_active" @update:model-value="form.is_active = $event === true" />
                    Active (offered for new products)
                </Label>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Image and process</CardTitle>
                <CardDescription>
                    Servers only ever run these images. The startup command runs as exec arguments, never through a
                    shell; use <code>{{ placeholder('KEY') }}</code> for variables.
                </CardDescription>
            </CardHeader>
            <CardContent class="grid gap-4 md:grid-cols-2">
                <div class="grid gap-2 md:col-span-2">
                    <Label for="docker_image">Default image</Label>
                    <Input id="docker_image" v-model="form.docker_image" class="font-mono" required />
                    <InputError :message="errors.docker_image" />
                </div>
                <div class="grid gap-2 md:col-span-2">
                    <div class="flex items-center justify-between">
                        <Label>Alternative images</Label>
                        <Button
                            type="button"
                            size="xs"
                            variant="outline"
                            @click="form.docker_images.push({ label: '', image: '' })"
                        >
                            <Plus /> Add image
                        </Button>
                    </div>
                    <div
                        v-for="(image, index) in form.docker_images"
                        :key="index"
                        class="grid gap-2 sm:grid-cols-[1fr_2fr_auto]"
                    >
                        <Input v-model="image.label" placeholder="Java 17" />
                        <Input v-model="image.image" placeholder="itzg/minecraft-server:java17" class="font-mono" />
                        <Button
                            type="button"
                            size="icon"
                            variant="ghost"
                            aria-label="Remove image"
                            @click="form.docker_images.splice(index, 1)"
                        >
                            <Trash2 />
                        </Button>
                        <InputError
                            class="sm:col-span-3"
                            :message="errors[`docker_images.${index}.image`] ?? errors[`docker_images.${index}.label`]"
                        />
                    </div>
                </div>
                <div class="grid gap-2 md:col-span-2">
                    <Label for="startup_command">Startup command (empty keeps the image's)</Label>
                    <Input id="startup_command" v-model="form.startup_command" class="font-mono" />
                    <InputError :message="errors.startup_command" />
                </div>
                <div class="grid gap-2">
                    <Label for="stop_command">Stop command (empty sends SIGTERM)</Label>
                    <Input id="stop_command" v-model="form.stop_command" class="font-mono" />
                    <InputError :message="errors.stop_command" />
                </div>
                <div class="grid gap-2">
                    <Label for="ready_pattern">Ready pattern (regular expression)</Label>
                    <Input id="ready_pattern" v-model="form.ready_pattern" class="font-mono" />
                    <InputError :message="errors.ready_pattern" />
                </div>
                <div class="grid gap-2">
                    <Label for="data_path">Data path in the container</Label>
                    <Input id="data_path" v-model="form.data_path" class="font-mono" required />
                    <InputError :message="errors.data_path" />
                </div>
                <div class="grid gap-2">
                    <Label for="console_exec">Console program (empty uses stdin)</Label>
                    <Input id="console_exec" v-model="form.console_exec" class="font-mono" placeholder="inject" />
                    <InputError :message="errors.console_exec" />
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Network</CardTitle>
                <CardDescription>
                    Set a port variable for games that listen where they're told, or the fixed port the game listens on.
                </CardDescription>
            </CardHeader>
            <CardContent class="grid gap-4 md:grid-cols-3">
                <div class="grid gap-2">
                    <Label for="port_env">Port variable</Label>
                    <Input id="port_env" v-model="form.port_env" class="font-mono" placeholder="SERVER_PORT" />
                    <InputError :message="errors.port_env" />
                </div>
                <div class="grid gap-2">
                    <Label for="container_port">Container port</Label>
                    <Input id="container_port" v-model="form.container_port" type="number" min="1" max="65535" />
                    <InputError :message="errors.container_port" />
                </div>
                <div class="grid gap-2">
                    <Label for="protocol">Protocol</Label>
                    <select
                        id="protocol"
                        v-model="form.protocol"
                        class="h-9 rounded-md border border-input bg-transparent px-3 text-sm shadow-xs"
                    >
                        <option value="tcp">TCP</option>
                        <option value="udp">UDP</option>
                        <option value="tcp_udp">TCP and UDP</option>
                    </select>
                    <InputError :message="errors.protocol" />
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Container security</CardTitle>
                <CardDescription>
                    Containers drop every capability and run as the unprivileged runtime user. Only loosen this for
                    images that need it; see docs/security.md.
                </CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-4">
                <Label class="flex items-center gap-2 font-normal">
                    <Checkbox
                        :model-value="form.read_only_rootfs"
                        @update:model-value="form.read_only_rootfs = $event === true"
                    />
                    Read-only root filesystem (writes go to the data path and /tmp)
                </Label>
                <Label class="flex items-center gap-2 font-normal">
                    <Checkbox
                        :model-value="form.run_as_root"
                        @update:model-value="form.run_as_root = $event === true"
                    />
                    Start as root (for images that drop privileges themselves)
                </Label>
                <div class="grid gap-2">
                    <Label>Capabilities to add back</Label>
                    <div class="flex flex-wrap gap-x-5 gap-y-2">
                        <Label
                            v-for="capability in capabilities"
                            :key="capability"
                            class="flex items-center gap-2 font-mono text-xs font-normal"
                        >
                            <Checkbox
                                :model-value="form.capabilities.includes(capability)"
                                @update:model-value="toggleCapability(capability, $event)"
                            />
                            {{ capability }}
                        </Label>
                    </div>
                    <InputError :message="errors.capabilities" />
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader class="flex flex-row items-start justify-between gap-4">
                <div class="grid gap-1.5">
                    <CardTitle>Variables</CardTitle>
                    <CardDescription>
                        Defaults may use <code>{{ placeholder('memory_mb') }}</code>,
                        <code>{{ placeholder('heap_mb') }}</code>, <code>{{ placeholder('disk_mb') }}</code>,
                        <code>{{ placeholder('cpu_percent') }}</code>, <code>{{ placeholder('port') }}</code> and
                        <code>{{ placeholder('server_name') }}</code>. Rules look like
                        <code>required|in:easy,hard</code>.
                    </CardDescription>
                </div>
                <Button type="button" size="sm" variant="outline" @click="addVariable"><Plus /> Add variable</Button>
            </CardHeader>
            <CardContent class="flex flex-col gap-4">
                <div
                    v-for="(variable, index) in form.variables"
                    :key="index"
                    class="grid gap-3 rounded-md border p-3 md:grid-cols-2"
                >
                    <div class="grid gap-1.5">
                        <Label :for="`variable-key-${index}`">Key</Label>
                        <Input :id="`variable-key-${index}`" v-model="variable.key" class="font-mono" />
                        <InputError :message="errors[`variables.${index}.key`]" />
                    </div>
                    <div class="grid gap-1.5">
                        <Label :for="`variable-label-${index}`">Label</Label>
                        <Input :id="`variable-label-${index}`" v-model="variable.label" />
                        <InputError :message="errors[`variables.${index}.label`]" />
                    </div>
                    <div class="grid gap-1.5">
                        <Label :for="`variable-default-${index}`">Default</Label>
                        <Input :id="`variable-default-${index}`" v-model="variable.default" class="font-mono" />
                        <InputError :message="errors[`variables.${index}.default`]" />
                    </div>
                    <div class="grid gap-1.5">
                        <Label :for="`variable-rules-${index}`">Rules</Label>
                        <Input :id="`variable-rules-${index}`" v-model="variable.rules" class="font-mono" />
                        <InputError :message="errors[`variables.${index}.rules`]" />
                    </div>
                    <div class="grid gap-1.5 md:col-span-2">
                        <Label :for="`variable-description-${index}`">Description</Label>
                        <Input :id="`variable-description-${index}`" v-model="variable.description" />
                    </div>
                    <p
                        v-if="variable.choices.length > 0 || variable.order_option"
                        class="text-xs text-muted-foreground md:col-span-2"
                    >
                        <template v-if="variable.choices.length > 0">
                            Choices: {{ variable.choices.map((choice) => choice.label).join(', ') }}.
                        </template>
                        <template v-if="variable.order_option">
                            Asked when ordering{{ variable.order_option.required ? ' on every product' : '' }}.
                        </template>
                        Edit choices and order options in the template file (export, change, import).
                    </p>
                    <div class="flex items-center justify-between md:col-span-2">
                        <Label class="flex items-center gap-2 font-normal">
                            <Checkbox
                                :model-value="variable.user_editable"
                                @update:model-value="variable.user_editable = $event === true"
                            />
                            Customers may change it
                        </Label>
                        <Label class="flex items-center gap-2 font-normal">
                            <Checkbox
                                :model-value="variable.secret"
                                @update:model-value="variable.secret = $event === true"
                            />
                            Secret
                        </Label>
                        <Button type="button" size="sm" variant="ghost" @click="form.variables.splice(index, 1)">
                            <Trash2 /> Remove
                        </Button>
                    </div>
                </div>
                <p v-if="form.variables.length === 0" class="text-sm text-muted-foreground">No variables yet.</p>
            </CardContent>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Notes</CardTitle>
            </CardHeader>
            <CardContent>
                <Textarea v-model="form.notes" rows="3" />
                <InputError :message="errors.notes" />
            </CardContent>
        </Card>

        <div class="flex justify-end gap-2">
            <Button variant="outline" as-child><Link href="/admin/game-templates">Cancel</Link></Button>
            <Button type="submit" :disabled="form.processing">{{
                template ? 'Save template' : 'Create template'
            }}</Button>
        </div>
    </form>
</template>
