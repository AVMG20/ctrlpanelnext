<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Download, Gamepad2, Import, Pencil, Plus, ShieldAlert, Trash2 } from '@lucide/vue';

import GameTemplateImport from '@/components/admin/GameTemplateImport.vue';
import DataTable from '@/components/DataTable.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { DataTableColumn } from '@/types';

defineOptions({ layout: AdminLayout });

interface GameTemplateRow {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    docker_image: string;
    protocol: 'tcp' | 'udp' | 'tcp_udp';
    run_as_root: boolean;
    capabilities: string[];
    read_only_rootfs: boolean;
    is_active: boolean;
    products_count: number;
}

defineProps<{ game_templates: GameTemplateRow[] }>();

const columns: DataTableColumn<GameTemplateRow>[] = [
    { key: 'name', label: 'Template', grow: true, sort: (template) => template.name },
    { key: 'docker_image', label: 'Image', hideBelow: 'md' },
    { key: 'protocol', label: 'Protocol', hideBelow: 'sm' },
    { key: 'products', label: 'Products', align: 'end', sort: (template) => template.products_count },
    { key: 'status', label: 'Status', hideBelow: 'lg' },
    { key: 'actions', label: 'Actions', srOnly: true, align: 'end' },
];

const protocols: Record<GameTemplateRow['protocol'], string> = { tcp: 'TCP', udp: 'UDP', tcp_udp: 'TCP + UDP' };

function destroy(template: GameTemplateRow) {
    if (confirm(`Delete the ${template.name} template?`)) {
        router.delete(`/admin/game-templates/${template.id}`, { preserveScroll: true });
    }
}

function matches(template: GameTemplateRow, query: string) {
    return [template.name, template.slug, template.docker_image].some((text) => text.toLowerCase().includes(query));
}
</script>

<template>
    <PageHeader title="Game templates" description="Docker images, startup commands and variables for each game.">
        <template #actions>
            <GameTemplateImport>
                <Button variant="outline"><Import /> Import template</Button>
            </GameTemplateImport>
            <Button as-child>
                <Link href="/admin/game-templates/create"><Plus /> New template</Link>
            </Button>
        </template>
    </PageHeader>

    <DataTable
        :rows="game_templates"
        :columns="columns"
        :row-key="(template) => template.id"
        :noun="['template', 'templates']"
        :matches="matches"
        search-placeholder="Search templates"
    >
        <template #cell-name="{ row: template }">
            <p class="font-medium">{{ template.name }}</p>
            <p v-if="template.description" class="line-clamp-1 max-w-xl text-xs text-muted-foreground">
                {{ template.description }}
            </p>
            <p
                v-if="template.run_as_root"
                class="mt-0.5 inline-flex items-center gap-1 text-xs text-warning"
                :title="`Starts as root and drops privileges itself; adds ${template.capabilities.join(', ') || 'no capabilities'}`"
            >
                <ShieldAlert class="size-3.5" /> Runs as root
            </p>
        </template>
        <template #cell-docker_image="{ row: template }">
            <code class="font-mono text-xs text-muted-foreground">{{ template.docker_image }}</code>
        </template>
        <template #cell-protocol="{ row: template }">
            <span class="text-muted-foreground">{{ protocols[template.protocol] }}</span>
        </template>
        <template #cell-products="{ row: template }">
            <span class="tabular-nums">{{ template.products_count }}</span>
        </template>
        <template #cell-status="{ row: template }">
            <Badge :variant="template.is_active ? 'secondary' : 'outline'">
                {{ template.is_active ? 'Active' : 'Inactive' }}
            </Badge>
        </template>

        <template #cell-actions="{ row: template }">
            <div class="flex justify-end gap-1">
                <Button variant="ghost" size="icon-sm" as-child>
                    <Link :href="`/admin/game-templates/${template.id}/edit`" :aria-label="`Edit ${template.name}`">
                        <Pencil />
                    </Link>
                </Button>
                <Button variant="ghost" size="icon-sm" as-child>
                    <a
                        :href="`/admin/game-templates/${template.id}/export`"
                        :download="`${template.slug}.json`"
                        :aria-label="`Export ${template.name}`"
                        :title="`Export ${template.slug}.json`"
                    >
                        <Download />
                    </a>
                </Button>
                <Button
                    variant="ghost"
                    size="icon-sm"
                    :aria-label="`Delete ${template.name}`"
                    :disabled="template.products_count > 0"
                    @click="destroy(template)"
                >
                    <Trash2 />
                </Button>
            </div>
        </template>

        <template #empty>
            <EmptyState
                :icon="Gamepad2"
                title="No game templates yet"
                description="A template describes how to install and run a game server."
            >
                <GameTemplateImport>
                    <Button><Import /> Import template</Button>
                </GameTemplateImport>
            </EmptyState>
        </template>
    </DataTable>
</template>
