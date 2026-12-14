<script setup lang="ts">
import { Form, Link, router, usePage } from '@inertiajs/vue3';
import { FlaskConical, LoaderCircle, ShieldCheck, UserRound } from '@lucide/vue';
import { ref } from 'vue';

import InputError from '@/components/InputError.vue';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/AuthLayout.vue';

defineOptions({ layout: AuthLayout });

defineProps<{ status?: string | null }>();

const page = usePage();

const demoAccounts = { admin: 'admin@example.com', customer: 'demo@example.com' } as const;
type DemoAccount = keyof typeof demoAccounts;

const signingInAs = ref<DemoAccount | null>(null);
const demoError = ref<string | null>(null);

function signInAs(account: DemoAccount) {
    signingInAs.value = account;
    demoError.value = null;

    router.post(
        '/login',
        { email: demoAccounts[account], password: 'password' },
        {
            onError: (errors) => (demoError.value = errors.email ?? 'That didn’t work. Try again.'),
            onFinish: () => (signingInAs.value = null),
        },
    );
}
</script>

<template>
    <div class="mb-8">
        <h1 class="display-line text-3xl sm:text-4xl">Welcome back</h1>
        <p class="mt-3 text-muted-foreground">Log in to manage your servers.</p>
    </div>

    <section v-if="page.props.demo" aria-labelledby="demo-heading" class="mb-8 rounded-md border-2 border-dashed p-4">
        <h2 id="demo-heading" class="flex items-center gap-2 text-sm font-bold">
            <FlaskConical class="size-4 text-primary" aria-hidden="true" />
            Try the live demo
        </h2>
        <p class="mt-1 text-sm text-muted-foreground">
            Sign in with one click. Game servers run on a simulated node, and everything resets daily.
        </p>
        <div class="mt-4 grid gap-2">
            <Button
                type="button"
                variant="press-quiet"
                size="lg"
                :disabled="signingInAs !== null"
                @click="signInAs('admin')"
            >
                <LoaderCircle v-if="signingInAs === 'admin'" class="animate-spin" />
                <ShieldCheck v-else />
                Sign in as admin
            </Button>
            <Button
                type="button"
                variant="press-quiet"
                size="lg"
                :disabled="signingInAs !== null"
                @click="signInAs('customer')"
            >
                <LoaderCircle v-if="signingInAs === 'customer'" class="animate-spin" />
                <UserRound v-else />
                Sign in as customer
            </Button>
        </div>
        <InputError class="mt-2" :message="demoError ?? undefined" />
    </section>

    <Alert v-if="status" class="mb-4 border-2 border-success bg-card text-success">
        <AlertDescription class="text-success">{{ status }}</AlertDescription>
    </Alert>

    <Form
        v-slot="{ errors, processing }"
        action="/login"
        method="post"
        :reset-on-error="['password']"
        class="flex flex-col gap-4"
    >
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
        <div class="grid content-start gap-2">
            <Label for="password">Password</Label>
            <Input
                class="h-12 rounded-sm border-2 border-muted-foreground text-base"
                id="password"
                name="password"
                type="password"
                autocomplete="current-password"
                required
            />
            <InputError :message="errors.password" />
        </div>
        <div class="flex items-center justify-between">
            <Label class="flex items-center gap-2 font-normal">
                <Checkbox name="remember" value="1" />
                Remember me
            </Label>
            <Link
                href="/forgot-password"
                class="text-sm font-bold whitespace-nowrap underline decoration-answer decoration-2 underline-offset-4"
            >
                Forgot password?
            </Link>
        </div>
        <Button type="submit" variant="press" size="xl" class="mt-2 w-full" :disabled="processing">
            <LoaderCircle v-if="processing" class="animate-spin" />
            Log in
        </Button>
    </Form>

    <p class="mt-8 text-sm text-muted-foreground">
        New here?
        <Link
            href="/register"
            class="font-bold text-foreground underline decoration-answer decoration-2 underline-offset-4"
            >Create an account</Link
        >
    </p>
</template>
