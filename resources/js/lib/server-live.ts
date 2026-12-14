import { computed, type ComputedRef, onBeforeUnmount, onMounted, type Ref, ref, shallowRef } from 'vue';
import { toast } from 'vue-sonner';

import { type AnsiSpan, ansiToSpans } from '@/lib/ansi';
import type { ServerStatus } from '@/types';

/** What the server's container is doing, as `runtime::PowerState` reports it. */
export type PowerState =
    | 'node_offline'
    | 'installing'
    | 'install_failed'
    | 'suspended'
    | 'stopped'
    | 'starting'
    | 'running'
    | 'stopping'
    | 'restoring';

export type PowerAction = 'start' | 'stop' | 'restart' | 'kill';

/** Whether the page's own WebSocket is up; separate from the server's state. */
export type Connection = 'connecting' | 'open' | 'reconnecting';

export interface LiveState {
    state: PowerState;
    /** Unix milliseconds the running container started at. */
    started_at: number | null;
    exit_code: number | null;
    oom_killed: boolean;
    message: string | null;
    disk_bytes: number;
    disk_limit_bytes: number;
    memory_limit_bytes: number;
    /** 100 is one full core. */
    cpu_limit_percent: number;
}

/** `[at_ms, cpu_percent, memory_bytes, rx_bytes_per_s, tx_bytes_per_s]`, as `runtime::stats::Sample` sends it. */
export type Sample = [number, number, number, number, number];

export interface Line {
    id: number;
    spans: AnsiSpan[];
}

interface Frame {
    type: string;
    seq?: number;
    data: unknown;
}

const MAX_LINES = 1000;
const WINDOW_MS = 60 * 60 * 1000;
const MAX_BACKOFF_MS = 15_000;
/** The page waits this long after its last user leaves before closing, so tab changes reuse the socket. */
const LINGER_MS = 5_000;

/** One server's live connection, shared by everything on the page that shows it. */
export class ServerLive {
    readonly connection = ref<Connection>('connecting');
    readonly state = shallowRef<LiveState | null>(null);
    readonly lines = shallowRef<Line[]>([]);
    readonly samples = shallowRef<Sample[]>([]);
    /** Server time minus this browser's time, so uptimes don't depend on the browser's clock. */
    readonly clockOffset = ref(0);

    private socket: WebSocket | null = null;
    private epoch: string | null = null;
    private lastSeq: number | null = null;
    private nextLineId = 0;
    private attempts = 0;
    private retry: ReturnType<typeof setTimeout> | undefined;
    private closing: ReturnType<typeof setTimeout> | undefined;
    private users = 0;
    private stopped = false;

    constructor(readonly uuid: string) {}

    acquire() {
        this.users++;
        clearTimeout(this.closing);
        registry.set(this.uuid, this);

        if (this.socket === null && this.retry === undefined) {
            this.stopped = false;
            this.connect();
        }
    }

    release() {
        this.users = Math.max(0, this.users - 1);

        if (this.users === 0) {
            this.closing = setTimeout(() => this.close(), LINGER_MS);
        }
    }

    /** Sends a console command; the console shows it once the server took it. */
    command(command: string): boolean {
        return this.send({ type: 'command', command });
    }

    power(action: PowerAction): boolean {
        return this.send({ type: 'power', action });
    }

    private send(message: object): boolean {
        if (this.socket?.readyState !== WebSocket.OPEN) {
            toast.error('Not connected to the server yet.');
            return false;
        }

        this.socket.send(JSON.stringify(message));
        return true;
    }

    private connect() {
        const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
        const resume = this.epoch !== null && this.lastSeq !== null ? `?epoch=${this.epoch}&after=${this.lastSeq}` : '';
        const socket = new WebSocket(`${scheme}://${location.host}/servers/${this.uuid}/live${resume}`);
        this.socket = socket;
        this.retry = undefined;

        socket.addEventListener('message', (event) => this.receive(JSON.parse(event.data as string) as Frame));
        socket.addEventListener('close', () => {
            if (this.socket !== socket) {
                return;
            }

            this.socket = null;
            if (this.stopped) {
                return;
            }

            this.connection.value = this.state.value === null ? 'connecting' : 'reconnecting';
            // Backs off from one second to fifteen, with jitter so a restarted panel isn't hit at once...
            const delay = Math.min(MAX_BACKOFF_MS, 1000 * 2 ** this.attempts) * (0.75 + Math.random() / 2);
            this.attempts++;
            this.retry = setTimeout(() => this.connect(), delay);
        });
    }

    private close() {
        this.stopped = true;
        clearTimeout(this.retry);
        this.retry = undefined;
        this.socket?.close();
        this.socket = null;
        if (registry.get(this.uuid) === this) {
            registry.delete(this.uuid);
        }
    }

    private receive(frame: Frame) {
        switch (frame.type) {
            case 'hello': {
                const hello = frame.data as { epoch: string; now: number };
                this.epoch = hello.epoch;
                this.clockOffset.value = hello.now - Date.now();
                this.attempts = 0;
                this.connection.value = 'open';
                break;
            }
            case 'reset':
                this.lines.value = [];
                this.lastSeq = null;
                break;
            case 'line':
                this.append(frame.data as string, frame.seq);
                break;
            case 'state':
                this.state.value = frame.data as LiveState;
                break;
            case 'history':
                this.mergeSamples(frame.data as Sample[]);
                break;
            case 'stats':
                this.mergeSamples([frame.data as Sample]);
                break;
            case 'error':
                toast.error((frame.data as { message: string }).message);
                break;
        }
    }

    private append(text: string, seq?: number) {
        if (seq !== undefined) {
            if (this.lastSeq !== null && seq <= this.lastSeq) {
                return;
            }
            this.lastSeq = seq;
        }

        this.lines.value = [...this.lines.value, { id: this.nextLineId++, spans: ansiToSpans(text) }].slice(-MAX_LINES);
    }

    /** Adds samples in time order, skipping ones already held, and drops what fell out of the hour. */
    private mergeSamples(incoming: Sample[]) {
        const current = this.samples.value;
        const last = current.at(-1)?.[0] ?? -Infinity;
        const newer = incoming.filter((sample) => sample[0] > last);
        const merged =
            newer.length === incoming.length || current.length === 0
                ? [...current, ...newer]
                : [...incoming, ...current].sort((a, b) => a[0] - b[0]).filter(unique);
        const cutoff = Date.now() + this.clockOffset.value - WINDOW_MS;

        this.samples.value = merged.filter((sample) => sample[0] >= cutoff);
    }
}

function unique(sample: Sample, index: number, samples: Sample[]): boolean {
    return index === 0 || samples[index - 1][0] !== sample[0];
}

const registry = new Map<string, ServerLive>();

/** The live connection for a server, shared by everything on the page that shows it. Call `acquire` and `release` around its use. */
export function serverLive(uuid: string): ServerLive {
    let live = registry.get(uuid);
    if (!live) {
        live = new ServerLive(uuid);
        registry.set(uuid, live);
    }

    return live;
}

/** The live connection for a server, held while the calling component is mounted. */
export function useServerLive(uuid: string): ServerLive {
    const live = serverLive(uuid);
    onMounted(() => live.acquire());
    onBeforeUnmount(() => live.release());

    return live;
}

/** A clock that ticks every second while the component is mounted, for uptimes. */
export function useNow(offset: Ref<number>): ComputedRef<number> {
    const now = ref(Date.now());
    let timer: ReturnType<typeof setInterval> | undefined;
    onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 1000)));
    onBeforeUnmount(() => clearInterval(timer));

    return computed(() => now.value + offset.value);
}

export type Tone = 'success' | 'info' | 'warning' | 'destructive' | 'muted';

/** How the page presents a server right now: the badge, the console placeholder, and the command input all read this. */
export interface StatusView {
    label: string;
    tone: Tone;
    pulsing: boolean;
    /** A sentence explaining the state, when it needs one. */
    detail: string | null;
    /** What the command input says; `null` when it accepts commands. */
    commandHint: string | null;
}

const ended: Partial<Record<ServerStatus, string>> = {
    cancelled: 'Cancelled',
    terminated: 'Terminated',
    deleting: 'Deleting',
};

export function describeStatus(
    connection: Connection,
    state: LiveState | null,
    status: ServerStatus,
    now: number,
): StatusView {
    const view = (label: string, tone: Tone, commandHint: string | null, extra: Partial<StatusView> = {}) => ({
        label,
        tone,
        pulsing: false,
        detail: null,
        commandHint,
        ...extra,
    });

    if (ended[status]) {
        return view(ended[status], 'muted', 'This server has ended', {
            detail: 'This server was cancelled and its files are removed. Your billing history keeps it.',
        });
    }

    if (connection === 'reconnecting') {
        return view('Reconnecting…', 'warning', 'Reconnecting…', { pulsing: true });
    }

    if (state === null) {
        return view('Connecting…', 'muted', 'Connecting…', { pulsing: true });
    }

    switch (state.state) {
        case 'node_offline':
            return view('Node offline', 'destructive', 'The node is offline', {
                detail: "The panel can't reach Docker on this node right now. Your server may still be running; this page updates as soon as the node answers again.",
            });
        case 'installing':
            return view('Installing', 'info', 'Installing…', { pulsing: true });
        case 'install_failed':
            return view('Install failed', 'destructive', 'The install failed', {
                detail: state.message ?? 'The install failed. Reinstall it from the Settings tab.',
            });
        case 'suspended':
            return view('Suspended', 'warning', 'This server is suspended', {
                detail: 'This server is suspended. Add credits to resume it.',
            });
        case 'stopped':
            return view('Offline', 'muted', 'Start the server to send commands', {
                detail: state.oom_killed
                    ? 'The server ran out of memory and was stopped.'
                    : state.exit_code !== null && state.exit_code !== 0
                      ? `The server stopped with exit code ${state.exit_code}.`
                      : null,
            });
        case 'starting':
            return view('Starting', 'info', 'The server is starting…', { pulsing: true });
        case 'stopping':
            return view('Stopping', 'warning', 'The server is stopping…', { pulsing: true });
        case 'restoring':
            return view('Restoring backup…', 'info', 'A backup is being restored…', {
                pulsing: true,
                detail: 'A backup is being restored. The server stays stopped until it finishes.',
            });
        case 'running':
            return view(
                state.started_at === null ? 'Running' : `Running · up ${formatUptime(now - state.started_at)}`,
                'success',
                null,
            );
    }
}

/** The live status of a server, for the component that calls it. */
export function useServerStatus(live: ServerLive, status: () => ServerStatus): ComputedRef<StatusView> {
    const now = useNow(live.clockOffset);

    return computed(() => describeStatus(live.connection.value, live.state.value, status(), now.value));
}

export function formatUptime(milliseconds: number): string {
    const seconds = Math.max(0, Math.floor(milliseconds / 1000));
    const days = Math.floor(seconds / 86400);
    const hours = Math.floor((seconds % 86400) / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);

    if (days > 0) {
        return `${days}d ${hours}h`;
    }

    if (hours > 0) {
        return `${hours}h ${minutes}m`;
    }

    return minutes > 0 ? `${minutes}m` : `${seconds}s`;
}

export function formatBytes(bytes: number, digits = 1): string {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let value = bytes;
    let unit = 0;

    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit++;
    }

    return `${unit === 0 ? Math.round(value) : Number(value.toFixed(digits))} ${units[unit]}`;
}
