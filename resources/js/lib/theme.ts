import { router } from '@inertiajs/vue3';

import type { ThemePreset } from '@/types';

/** Applies a theme preset's accent colors to the page. */
export function applyThemePreset(theme: ThemePreset) {
    document.documentElement.dataset.theme = theme;
}

/** The root view sets the preset on the first load; this keeps it current when branding changes later. */
export function syncThemePreset() {
    router.on('navigate', (event) => {
        const theme = event.detail.page.props.branding?.theme;

        if (theme) {
            applyThemePreset(theme);
        }
    });
}
