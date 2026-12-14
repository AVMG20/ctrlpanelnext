<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/AuthLayout.vue';

defineOptions({ layout: AuthLayout });

defineProps<{ status?: string | null }>();
</script>

<template>
    <div class="mb-8">
        <h1 class="display-line text-3xl sm:text-4xl">Reset your password</h1>
        <p class="mt-3 text-muted-foreground">We’ll email you a link to choose a new one.</p>
    </div>

    <Alert v-if="status" class="mb-4 border-2 border-success bg-card">
        <AlertDescription class="text-success">{{ status }}</AlertDescription>
    </Alert>

    <Form v-slot="{ errors, processing }" action="/forgot-password" method="post" class="flex flex-col gap-4">
        <div class="grid content-start gap-2">
            <Label for="email">Email</Label>
            <Input
                class="h-12 rounded-sm border-2 border-muted-foreground text-base"
                id="email"
                name="email"
                type="email"
                autocomplete="username"
                required
                autofocus
            />
            <InputError :message="errors.email" />
        </div>
        <Button type="submit" variant="press" size="xl" class="mt-2 w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Email reset link
        </Button>
    </Form>

    <p class="mt-8 text-sm text-muted-foreground">
        Remembered it?
        <Link
            href="/login"
            class="font-bold text-foreground underline decoration-answer decoration-2 underline-offset-4"
            >Back to login</Link
        >
    </p>
</template>
