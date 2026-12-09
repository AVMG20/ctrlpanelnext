<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/AuthLayout.vue';

defineOptions({ layout: AuthLayout });

defineProps<{ status?: string | null }>();
</script>

<template>
    <div class="mb-6 text-center">
        <h1 class="text-xl font-semibold">Welcome back</h1>
        <p class="mt-1 text-sm text-muted-foreground">Log in to manage your servers.</p>
    </div>

    <Alert v-if="status" class="mb-4 border-success/30 bg-success/10 text-success">
        <AlertDescription class="text-success">{{ status }}</AlertDescription>
    </Alert>

    <Form
        v-slot="{ errors, processing }"
        action="/login"
        method="post"
        :reset-on-error="['password']"
        class="flex flex-col gap-4"
    >
        <div class="grid gap-2">
            <Label for="email">Email</Label>
            <Input id="email" name="email" type="email" autocomplete="username" required autofocus />
            <InputError :message="errors.email" />
        </div>
        <div class="grid gap-2">
            <div class="flex items-center justify-between">
                <Label for="password">Password</Label>
                <Link href="/forgot-password" class="text-xs text-muted-foreground hover:text-foreground">
                    Forgot password?
                </Link>
            </div>
            <Input id="password" name="password" type="password" autocomplete="current-password" required />
            <InputError :message="errors.password" />
        </div>
        <Label class="flex items-center gap-2 font-normal">
            <Checkbox name="remember" value="1" />
            Remember me
        </Label>
        <Button type="submit" class="w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Log in
        </Button>
    </Form>

    <p class="mt-6 text-center text-sm text-muted-foreground">
        New here? <Link href="/register" class="font-medium text-primary hover:underline">Create an account</Link>
    </p>
</template>
