import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';

import { showFlashToasts } from '@/lib/flash';
import { syncThemePreset } from '@/lib/theme';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: 'var(--primary)',
    },
});

if (typeof window !== 'undefined') {
    showFlashToasts();
    syncThemePreset();
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
