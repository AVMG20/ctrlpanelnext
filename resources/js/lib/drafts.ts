import { router } from '@inertiajs/vue3';
import { useDebounceFn, useEventListener } from '@vueuse/core';
import { computed, onBeforeUnmount, ref, watch } from 'vue';

export type DraftStatus = 'published' | 'pending' | 'saving' | 'saved' | 'error';

interface DraftOptions {
    /** The draft's URL: `PUT` autosaves it, `GET` previews it, and `DELETE` discards it. */
    url: string;
    /** The form fields to keep, as the draft endpoint reads them. */
    payload: () => object;
    /** When the existing draft was saved, or `null` when the form shows the published values. */
    savedAt: string | null;
}

const AUTOSAVE_DELAY = 1000;

/**
 * Autosaves an admin edit form to its server-side draft while the admin types. Drafts are never
 * public; saving the form publishes it and clears the draft.
 */
export function useDraft(options: DraftOptions) {
    const status = ref<DraftStatus>(options.savedAt ? 'saved' : 'published');
    const savedAt = ref<Date | null>(options.savedAt ? new Date(options.savedAt) : null);
    const error = ref<string | null>(null);

    let stopped = false;
    let request: Promise<void> | null = null;
    let queued = false;

    const hasDraft = computed(() => savedAt.value !== null);

    const debouncedSave = useDebounceFn(() => save(), AUTOSAVE_DELAY);

    watch(
        () => JSON.stringify(options.payload()),
        () => {
            if (stopped) {
                return;
            }

            status.value = 'pending';
            void debouncedSave();
        },
    );

    async function save(): Promise<void> {
        if (stopped || status.value !== 'pending') {
            return;
        }

        if (request) {
            queued = true;

            return request;
        }

        status.value = 'saving';
        request = send()
            .catch(() => {
                status.value = 'error';
                error.value = 'Couldn’t reach the server, so the draft wasn’t saved.';
            })
            .finally(() => {
                request = null;

                if (queued) {
                    queued = false;
                    status.value = 'pending';
                    void save();
                }
            });

        return request;
    }

    async function send() {
        const response = await fetch(options.url, {
            method: 'PUT',
            headers: headers(),
            body: JSON.stringify(options.payload()),
            credentials: 'same-origin',
        });

        if (stopped || queued) {
            return;
        }

        if (response.ok) {
            const body = (await response.json()) as { saved_at: string | null };
            savedAt.value = body.saved_at ? new Date(body.saved_at) : new Date();
            status.value = 'saved';
            error.value = null;

            return;
        }

        status.value = 'error';
        error.value =
            response.status === 422
                ? (((await response.json()) as { message?: string }).message ?? 'Some fields are invalid.')
                : 'The draft couldn’t be saved.';
    }

    /** Saves pending edits right away, such as before opening the preview. */
    async function flush() {
        if (status.value === 'pending') {
            await save();
        } else if (request) {
            await request;
        }
    }

    /** Saves pending edits as the page goes away; `keepalive` lets the request outlive the page. */
    function flushOnLeave() {
        if (stopped || status.value !== 'pending') {
            return;
        }

        void fetch(options.url, {
            method: 'PUT',
            headers: headers(),
            body: JSON.stringify(options.payload()),
            credentials: 'same-origin',
            keepalive: true,
        });
    }

    /** Stops autosaving, such as while the form publishes. */
    function pause() {
        stopped = true;
    }

    /** Autosaves again after publishing failed, keeping the edits as a draft. */
    function resume() {
        stopped = false;
        status.value = 'pending';
        void debouncedSave();
    }

    /** Marks the form's values as published, once saving the form succeeded. */
    function published() {
        stopped = false;
        status.value = 'published';
        savedAt.value = null;
        error.value = null;
    }

    function discard() {
        stopped = true;
        router.delete(options.url, { preserveScroll: true, preserveState: false });
    }

    async function openPreview() {
        if (status.value !== 'pending' && !request) {
            window.open(options.url, '_blank');

            return;
        }

        const tab = window.open('', '_blank');
        await flush();

        if (tab) {
            tab.location.href = options.url;
        }
    }

    useEventListener(typeof window === 'undefined' ? undefined : window, 'pagehide', flushOnLeave);
    onBeforeUnmount(flushOnLeave);

    return { status, savedAt, error, hasDraft, flush, pause, resume, published, discard, openPreview };
}

function headers(): Record<string, string> {
    const token = document.cookie
        .split('; ')
        .find((cookie) => cookie.startsWith('XSRF-TOKEN='))
        ?.slice('XSRF-TOKEN='.length);

    return {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
        ...(token ? { 'X-XSRF-TOKEN': decodeURIComponent(token) } : {}),
    };
}
