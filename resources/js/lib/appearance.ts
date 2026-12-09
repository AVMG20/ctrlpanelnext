import { ref } from 'vue';

export type Appearance = 'dark' | 'light';

const STORAGE_KEY = 'appearance';

function readAppearance(): Appearance {
    if (typeof document === 'undefined') {
        return 'dark';
    }

    return document.documentElement.classList.contains('dark') ? 'dark' : 'light';
}

const appearance = ref<Appearance>(readAppearance());

export function useAppearance() {
    function setAppearance(value: Appearance) {
        appearance.value = value;
        document.documentElement.classList.toggle('dark', value === 'dark');

        try {
            localStorage.setItem(STORAGE_KEY, value);
        } catch {
            // Storage can be unavailable (private mode); the choice then lasts for this page only...
        }
    }

    function toggleAppearance() {
        setAppearance(appearance.value === 'dark' ? 'light' : 'dark');
    }

    return { appearance, setAppearance, toggleAppearance };
}
