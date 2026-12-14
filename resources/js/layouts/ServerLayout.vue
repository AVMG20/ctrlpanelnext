<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { Check, Copy } from '@lucide/vue';
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import { toast } from 'vue-sonner';

import LiveStatusBadge from '@/components/server/LiveStatusBadge.vue';
import { describeStatus, serverLive, useNow } from '@/lib/server-live';
import type { ServerSummary } from '@/types';

const page = usePage<{ server: ServerSummary }>();
const server = computed(() => page.props.server);

// The layout holds the live connection, so it stays open while moving between tabs...
const live = shallowRef(serverLive(server.value.uuid));
const nav = ref<HTMLElement | null>(null);
onMounted(() => {
    live.value.acquire();
    // On a phone the tabs scroll sideways; keep the open one in view...
    nav.value?.querySelector('[aria-current=page]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
});
onBeforeUnmount(() => live.value.release());
watch(
    () => server.value.uuid,
    (uuid) => {
        live.value.release();
        live.value = serverLive(uuid);
        live.value.acquire();
    },
);

const offset = computed(() => live.value.clockOffset.value);
const now = useNow(offset);
const status = computed(() =>
    describeStatus(live.value.connection.value, live.value.state.value, server.value.status, now.value),
);

const billingNotice = computed(() => {
    if (server.value.status === 'suspended') {
        return server.value.suspension_reason === 'insufficient_credits'
            ? 'Suspended: your balance ran out. Add credits and the server resumes on its own.'
            : 'Suspended by an administrator. Contact support to resume it.';
    }

    return null;
});

const copied = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

async function copyAddress() {
    if (!server.value.address) {
        return;
    }

    try {
        await navigator.clipboard.writeText(server.value.address);
        copied.value = true;
        clearTimeout(copiedTimer);
        copiedTimer = setTimeout(() => (copied.value = false), 1500);
    } catch {
        toast.error("Couldn't copy the address.");
    }
}

const tabs = computed(() => {
    const base = `/servers/${server.value.uuid}`;

    return [
        { title: 'Console', href: base, exact: true },
        { title: 'Files', href: `${base}/files` },
        { title: 'Backups', href: `${base}/backups` },
        { title: 'Network', href: `${base}/network` },
        { title: 'Startup', href: `${base}/startup` },
        { title: 'Settings', href: `${base}/settings` },
    ];
});

function isCurrent(href: string, exact = false) {
    const path = page.url.split('?')[0];

    return exact ? path === href : path === href || path.startsWith(`${href}/`);
}
</script>

<template>
    <div class="flex flex-col gap-6">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div class="min-w-0">
                <h1 class="truncate text-2xl font-semibold tracking-tight">{{ server.name }}</h1>
                <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-muted-foreground">
                    <span>{{ server.game }}</span>
                    <template v-if="server.product">
                        <span aria-hidden="true">·</span>
                        <span>{{ server.product }}</span>
                    </template>
                    <template v-if="server.address">
                        <span aria-hidden="true">·</span>
                        <button
                            type="button"
                            class="group inline-flex items-center gap-1.5 rounded-md px-1 -mx-1 font-mono text-[13px] text-foreground transition-colors hover:bg-muted"
                            :title="`Copy ${server.address}`"
                            @click="copyAddress"
                        >
                            {{ server.address }}
                            <Check v-if="copied" class="size-3.5 text-success" aria-hidden="true" />
                            <Copy
                                v-else
                                class="size-3.5 text-muted-foreground transition-colors group-hover:text-foreground"
                                aria-hidden="true"
                            />
                            <span class="sr-only">{{ copied ? 'Copied' : 'Copy address' }}</span>
                        </button>
                    </template>
                </div>
            </div>
            <LiveStatusBadge :status="status" class="self-start" />
        </div>

        <p
            v-if="billingNotice"
            class="rounded-lg border border-warning/30 bg-warning/10 px-4 py-2.5 text-sm text-warning"
            role="status"
        >
            {{ billingNotice }}
            <Link href="/billing" class="ml-1 font-medium underline underline-offset-4">Billing</Link>
        </p>

        <nav ref="nav" class="-mb-px flex gap-1 overflow-x-auto border-b">
            <Link
                v-for="tab in tabs"
                :key="tab.href"
                :href="tab.href"
                :aria-current="isCurrent(tab.href, tab.exact) ? 'page' : undefined"
                preserve-scroll
                :class="[
                    'border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap transition-colors',
                    isCurrent(tab.href, tab.exact)
                        ? 'border-primary text-foreground'
                        : 'border-transparent text-muted-foreground hover:text-foreground',
                ]"
            >
                {{ tab.title }}
            </Link>
        </nav>

        <slot />
    </div>
</template>
