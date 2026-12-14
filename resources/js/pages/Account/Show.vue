<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AppLayout from '@/layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);
</script>

<template>
    <PageHeader title="Account" description="Your profile and security settings." />

    <div class="grid gap-6 lg:grid-cols-2">
        <Card>
            <CardHeader>
                <CardTitle>Profile</CardTitle>
                <CardDescription>How you appear across the panel.</CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-4">
                <div class="grid content-start gap-2">
                    <Label for="name">Name</Label>
                    <Input id="name" :model-value="user?.name ?? ''" readonly />
                </div>
                <div class="grid content-start gap-2">
                    <Label for="email">Email</Label>
                    <Input id="email" :model-value="user?.email ?? ''" readonly />
                </div>
            </CardContent>
            <CardFooter><Button disabled>Save changes</Button></CardFooter>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>Security</CardTitle>
                <CardDescription>Keep your account and servers safe.</CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-4 text-sm text-muted-foreground">
                <p>Change your password and sign out of other devices. Two-factor authentication is on the way.</p>
            </CardContent>
            <CardFooter><Button variant="outline" disabled>Change password</Button></CardFooter>
        </Card>
    </div>
</template>
