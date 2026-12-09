<script setup lang="ts">
import { Cpu, HardDrive, MemoryStick, Play, RotateCw, Square, Terminal } from '@lucide/vue';

import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Progress } from '@/components/ui/progress';
import AppLayout from '@/layouts/AppLayout.vue';
import ServerLayout from '@/layouts/ServerLayout.vue';
import { formatMemory } from '@/lib/credits';
import type { ServerSummary } from '@/types';

defineOptions({ layout: [AppLayout, ServerLayout] });

defineProps<{ server: ServerSummary }>();
</script>

<template>
    <div class="grid gap-6 xl:grid-cols-[1fr_18rem]">
        <div
            class="flex flex-col overflow-hidden rounded-lg border bg-[oklch(0.13_0.01_266)] text-[oklch(0.9_0.01_264)]"
        >
            <div class="flex items-center justify-between border-b border-white/10 px-4 py-2.5">
                <span class="flex items-center gap-2 text-xs font-medium text-white/60">
                    <Terminal class="size-3.5" /> Console
                </span>
                <div class="flex gap-1.5">
                    <Button size="xs" variant="secondary" disabled><Play /> Start</Button>
                    <Button size="xs" variant="secondary" disabled><RotateCw /> Restart</Button>
                    <Button size="xs" variant="destructive" disabled><Square /> Stop</Button>
                </div>
            </div>
            <div class="h-96 overflow-y-auto p-4 font-mono text-xs leading-relaxed">
                <p class="text-white/40">[panel] Waiting for the server to connect…</p>
                <p class="text-white/40">[panel] Live console output will stream here once the server is running.</p>
            </div>
            <div class="border-t border-white/10 p-2">
                <Input
                    disabled
                    placeholder="Type a command…"
                    class="border-white/10 bg-transparent font-mono text-xs text-white placeholder:text-white/30"
                />
            </div>
        </div>

        <div class="flex flex-col gap-4">
            <Card class="gap-3">
                <CardHeader
                    ><CardTitle class="flex items-center gap-2 text-sm"
                        ><Cpu class="size-4 text-primary" /> CPU</CardTitle
                    ></CardHeader
                >
                <CardContent class="flex flex-col gap-2">
                    <Progress :model-value="0" />
                    <p class="text-xs text-muted-foreground">0% of {{ server.cpu_percent }}%</p>
                </CardContent>
            </Card>
            <Card class="gap-3">
                <CardHeader>
                    <CardTitle class="flex items-center gap-2 text-sm"
                        ><MemoryStick class="size-4 text-primary" /> Memory</CardTitle
                    >
                </CardHeader>
                <CardContent class="flex flex-col gap-2">
                    <Progress :model-value="0" />
                    <p class="text-xs text-muted-foreground">0 MB of {{ formatMemory(server.memory_mb) }}</p>
                </CardContent>
            </Card>
            <Card class="gap-3">
                <CardHeader>
                    <CardTitle class="flex items-center gap-2 text-sm"
                        ><HardDrive class="size-4 text-primary" /> Disk</CardTitle
                    >
                </CardHeader>
                <CardContent class="flex flex-col gap-2">
                    <Progress :model-value="0" />
                    <p class="text-xs text-muted-foreground">0 MB of {{ formatMemory(server.disk_mb) }}</p>
                </CardContent>
            </Card>
        </div>
    </div>
</template>
