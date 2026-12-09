<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/AuthLayout.vue';

defineOptions({ layout: AuthLayout });
</script>

<template>
    <div class="mb-6 text-center">
        <h1 class="text-xl font-semibold">Create your account</h1>
        <p class="mt-1 text-sm text-muted-foreground">Start hosting game servers in minutes.</p>
    </div>

    <Form
        v-slot="{ errors, processing }"
        action="/register"
        method="post"
        :reset-on-error="['password', 'password_confirmation']"
        class="flex flex-col gap-4"
    >
        <div class="grid gap-2">
            <Label for="name">Name</Label>
            <Input id="name" name="name" autocomplete="name" required autofocus />
            <InputError :message="errors.name" />
        </div>
        <div class="grid gap-2">
            <Label for="email">Email</Label>
            <Input id="email" name="email" type="email" autocomplete="username" required />
            <InputError :message="errors.email" />
        </div>
        <div class="grid gap-2">
            <Label for="password">Password</Label>
            <Input id="password" name="password" type="password" autocomplete="new-password" required />
            <InputError :message="errors.password" />
        </div>
        <div class="grid gap-2">
            <Label for="password_confirmation">Confirm password</Label>
            <Input
                id="password_confirmation"
                name="password_confirmation"
                type="password"
                autocomplete="new-password"
                required
            />
            <InputError :message="errors.password_confirmation" />
        </div>
        <Button type="submit" class="w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Create account
        </Button>
    </Form>

    <p class="mt-6 text-center text-sm text-muted-foreground">
        Already have an account? <Link href="/login" class="font-medium text-primary hover:underline">Log in</Link>
    </p>
</template>
