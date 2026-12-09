import type { FlashMessages, SharedProps } from '@/types';
import '@inertiajs/core';

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: SharedProps;
        flashDataType: FlashMessages;
    }
}
