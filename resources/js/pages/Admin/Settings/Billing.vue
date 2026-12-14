<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { ArrowLeft, LoaderCircle } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import PageHeader from '@/components/PageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AdminLayout from '@/layouts/AdminLayout.vue';

defineOptions({ layout: AdminLayout });

defineProps<{
    settings: { grace_period_days: number; low_balance_warning_hours: number; minimum_balance_hours: number };
}>();

const fields = [
    {
        name: 'grace_period_days',
        label: 'Grace period',
        unit: 'days',
        min: 1,
        max: 365,
        hint: 'How long a server suspended for unpaid credits is kept before it is deleted. Customers are warned a day before.',
    },
    {
        name: 'low_balance_warning_hours',
        label: 'Low balance warning',
        unit: 'hours',
        min: 0,
        max: 720,
        hint: 'Customers are warned once their balance covers fewer than this many hours of their servers. 0 turns warnings off.',
    },
    {
        name: 'minimum_balance_hours',
        label: 'Minimum balance to order',
        unit: 'hours',
        min: 0,
        max: 720,
        hint: 'Hours of running cost a customer must hold on top of the setup fee and first hour before ordering a server.',
    },
] as const;
</script>

<template>
    <div>
        <Link
            href="/admin/settings"
            class="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
        >
            <ArrowLeft class="size-4" /> Settings
        </Link>
    </div>
    <PageHeader
        title="Billing settings"
        description="Servers are prepaid by the hour. These rules decide when customers are warned, suspended and deleted."
    />

    <Card class="max-w-2xl">
        <CardHeader>
            <CardTitle>Hourly billing</CardTitle>
            <CardDescription>Changes apply from the next billing run, within a minute.</CardDescription>
        </CardHeader>
        <Form
            v-slot="{ errors, processing }"
            action="/admin/settings/billing"
            method="put"
            :options="{ preserveScroll: true }"
            class="flex flex-col gap-6"
        >
            <CardContent class="flex flex-col gap-5">
                <div v-for="field in fields" :key="field.name" class="grid content-start gap-2">
                    <Label :for="field.name">{{ field.label }}</Label>
                    <div class="flex items-center gap-2">
                        <Input
                            :id="field.name"
                            :name="field.name"
                            type="number"
                            :min="field.min"
                            :max="field.max"
                            :default-value="settings[field.name]"
                            class="w-32 tabular-nums"
                            required
                        />
                        <span class="text-sm text-muted-foreground">{{ field.unit }}</span>
                    </div>
                    <p class="text-xs text-muted-foreground">{{ field.hint }}</p>
                    <InputError :message="errors[field.name]" />
                </div>
            </CardContent>
            <CardFooter>
                <Button type="submit" :disabled="processing">
                    <LoaderCircle v-if="processing" class="animate-spin" />
                    Save settings
                </Button>
            </CardFooter>
        </Form>
    </Card>
</template>
