<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { ExternalLink, LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import RichTextEditor from '@/components/RichTextEditor.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { StoreContent } from '@/types';

defineOptions({ layout: AdminLayout });

const props = defineProps<{ content: StoreContent }>();

const form = useForm({
    header_html: props.content.header_html,
    footer_html: props.content.footer_html,
});

function submit() {
    form.put('/admin/settings/store', { preserveScroll: true });
}
</script>

<template>
    <PageHeader title="Store content" description="Announcements and notes shown on every storefront page.">
        <template #actions>
            <Button variant="outline" as-child
                ><Link href="/"><ExternalLink /> View store</Link></Button
            >
        </template>
    </PageHeader>

    <form class="grid max-w-4xl gap-6" @submit.prevent="submit">
        <Card>
            <CardHeader>
                <CardTitle>Header</CardTitle>
                <CardDescription>Shown below the navigation, such as a sale or maintenance notice.</CardDescription>
            </CardHeader>
            <CardContent class="grid content-start gap-2">
                <Label for="header_html" class="sr-only">Header</Label>
                <RichTextEditor id="header_html" v-model="form.header_html" placeholder="Spring sale: 20% off…" />
                <InputError :message="form.errors.header_html" />
            </CardContent>
        </Card>
        <Card>
            <CardHeader>
                <CardTitle>Footer</CardTitle>
                <CardDescription>Shown above the page footer, such as support hours or legal links.</CardDescription>
            </CardHeader>
            <CardContent class="grid content-start gap-2">
                <Label for="footer_html" class="sr-only">Footer</Label>
                <RichTextEditor id="footer_html" v-model="form.footer_html" />
                <InputError :message="form.errors.footer_html" />
            </CardContent>
        </Card>
        <div>
            <Button type="submit" :disabled="form.processing">
                <LoaderCircle v-if="form.processing" class="animate-spin" />
                Save store content
            </Button>
        </div>
    </form>
</template>
