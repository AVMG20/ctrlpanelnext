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
    <div class="mb-6 text-center">
        <h1 class="text-xl font-semibold">Reset your password</h1>
        <p class="mt-1 text-sm text-muted-foreground">We'll email you a link to choose a new one.</p>
    </div>

    <Alert v-if="status" class="mb-4 border-success/30 bg-success/10">
        <AlertDescription class="text-success">{{ status }}</AlertDescription>
    </Alert>

    <Form v-slot="{ errors, processing }" action="/forgot-password" method="post" class="flex flex-col gap-4">
        <div class="grid gap-2">
            <Label for="email">Email</Label>
            <Input id="email" name="email" type="email" autocomplete="username" required autofocus />
            <InputError :message="errors.email" />
        </div>
        <Button type="submit" class="w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Email reset link
        </Button>
    </Form>

    <p class="mt-6 text-center text-sm text-muted-foreground">
        Remembered it? <Link href="/login" class="font-medium text-primary hover:underline">Back to login</Link>
    </p>
</template>
