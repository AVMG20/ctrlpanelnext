import { router } from '@inertiajs/vue3';
import { toast } from 'vue-sonner';

import type { FlashMessages } from '@/types';

const kinds = ['success', 'error', 'warning', 'info'] as const;

/** Shows `inertia::flash("success" | "error" | "warning" | "info", "...")` messages as toasts. */
export function showFlashToasts() {
    router.on('flash', (event) => {
        const flash: FlashMessages = event.detail.flash;

        for (const kind of kinds) {
            const message = flash[kind];

            if (typeof message === 'string' && message !== '') {
                toast[kind](message);
            }
        }
    });
}
