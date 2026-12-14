<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/AuthLayout.vue';

defineOptions({ layout: AuthLayout });

defineProps<{ token: string; email: string }>();
</script>

<template>
    <div class="mb-8">
        <h1 class="display-line text-3xl sm:text-4xl">Choose a new password</h1>
        <p class="mt-3 text-muted-foreground">You’ll be logged out on your other devices.</p>
    </div>

    <Form
        v-slot="{ errors, processing }"
        action="/reset-password"
        method="post"
        :reset-on-error="['password', 'password_confirmation']"
        class="flex flex-col gap-4"
    >
        <input type="hidden" name="token" :value="token" />
        <div class="grid content-start gap-2">
            <Label for="email">Email</Label>
            <Input
                class="h-12 rounded-sm border-2 border-muted-foreground text-base"
                id="email"
                name="email"
                type="email"
                :model-value="email"
                autocomplete="username"
                readonly
            />
            <InputError :message="errors.email" />
        </div>
        <div class="grid content-start gap-2">
            <Label for="password">New password</Label>
            <Input
                class="h-12 rounded-sm border-2 border-muted-foreground text-base"
                id="password"
                name="password"
                type="password"
                autocomplete="new-password"
                required
                autofocus
            />
            <InputError :message="errors.password" />
        </div>
        <div class="grid content-start gap-2">
            <Label for="password_confirmation">Confirm password</Label>
            <Input
                class="h-12 rounded-sm border-2 border-muted-foreground text-base"
                id="password_confirmation"
                name="password_confirmation"
                type="password"
                autocomplete="new-password"
                required
            />
            <InputError :message="errors.password_confirmation" />
        </div>
        <Button type="submit" variant="press" size="xl" class="mt-2 w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Reset password
        </Button>
    </Form>
</template>
