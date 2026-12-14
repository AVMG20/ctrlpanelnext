<script setup lang="ts">
import { SlidersHorizontal } from '@lucide/vue';

import InputError from '@/components/InputError.vue';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { Switch } from '@/components/ui/switch';
import type { OptionKind, OptionTerms, TemplateOrderOption } from '@/types';

const props = defineProps<{
    templateName: string | null;
    options: TemplateOrderOption[];
    errors: Record<string, string | undefined>;
}>();

/** One entry per template order option, in the template's order. */
const terms = defineModel<OptionTerms[]>('terms', { required: true });

const displayLabels: Record<OptionKind, string> = {
    radio: 'Shown as cards',
    select: 'Shown as a dropdown',
    toggle: 'Shown as a switch',
};

function termsOf(option: TemplateOrderOption): OptionTerms | undefined {
    return terms.value.find((entry) => entry.env_key === option.key);
}

function choiceTerms(option: TemplateOrderOption, value: string) {
    return termsOf(option)?.choices.find((choice) => choice.value === value);
}

function error(option: TemplateOrderOption, field: string): string | undefined {
    const index = terms.value.findIndex((entry) => entry.env_key === option.key);

    return props.errors[`options.${index}.${field}`];
}

function choiceError(option: TemplateOrderOption, value: string): string | undefined {
    const entry = termsOf(option);
    const index = entry?.choices.findIndex((choice) => choice.value === value) ?? -1;

    return error(option, `choices.${index}.price_per_month`);
}

/** Unselling the default moves it to the first choice still sold. */
function sell(option: TemplateOrderOption, value: string, sold: boolean) {
    const entry = termsOf(option);
    const choice = choiceTerms(option, value);

    if (!entry || !choice) {
        return;
    }

    choice.is_offered = sold;
    if (!sold && entry.default === value) {
        entry.default = entry.choices.find((candidate) => candidate.is_offered)?.value ?? null;
    }
    if (sold && entry.default === null) {
        entry.default = value;
    }
}

function switchState(option: TemplateOrderOption, index: number): string | null {
    return option.display === 'toggle' ? (index === 0 ? 'Off' : 'On') : null;
}

function defaultLabel(option: TemplateOrderOption): string {
    return option.choices.find((choice) => choice.value === option.default)?.label ?? option.default;
}
</script>

<template>
    <Card>
        <CardHeader>
            <CardTitle>Configuration options</CardTitle>
            <CardDescription>
                What customers choose when they order, inherited from the game template. Pick which choices this plan
                sells and what they cost extra.
            </CardDescription>
        </CardHeader>
        <CardContent>
            <div
                v-if="options.length === 0"
                class="flex flex-col items-center gap-2 rounded-lg border border-dashed px-6 py-8 text-center"
            >
                <SlidersHorizontal class="size-5 text-muted-foreground" />
                <p class="text-sm text-muted-foreground">
                    <template v-if="templateName"
                        >{{ templateName }} has no order options, so every server of this plan is set up the same
                        way.</template
                    >
                    <template v-else>Choose a game template to see its options.</template>
                </p>
            </div>

            <ul v-else class="divide-y rounded-lg border">
                <li v-for="option in options" :key="option.key" class="flex flex-col gap-4 p-4">
                    <div class="flex items-start justify-between gap-4">
                        <div class="min-w-0">
                            <div class="flex flex-wrap items-center gap-2">
                                <span class="font-medium">{{ option.label }}</span>
                                <Badge :variant="option.required ? 'secondary' : 'outline'">
                                    {{ option.required ? 'Required' : 'Optional' }}
                                </Badge>
                                <span class="text-xs text-muted-foreground">{{ displayLabels[option.display] }}</span>
                            </div>
                            <p v-if="option.hint" class="mt-1 text-sm text-muted-foreground">{{ option.hint }}</p>
                        </div>
                        <Label class="flex shrink-0 items-center gap-2 font-normal">
                            Offer
                            <Switch
                                :model-value="option.required || termsOf(option)?.is_offered"
                                :disabled="option.required"
                                :aria-label="`Offer ${option.label}`"
                                @update:model-value="
                                    (offered) => {
                                        const entry = termsOf(option);
                                        if (entry) entry.is_offered = offered;
                                    }
                                "
                            />
                        </Label>
                    </div>

                    <div v-if="option.required || termsOf(option)?.is_offered" class="flex flex-col gap-2">
                        <RadioGroup
                            :model-value="termsOf(option)?.default ?? undefined"
                            class="grid grid-cols-[auto_minmax(0,1fr)_7rem_auto] items-center gap-x-4 gap-y-1"
                            :aria-label="`Default ${option.label}`"
                            @update:model-value="
                                (value) => {
                                    const entry = termsOf(option);
                                    if (entry) entry.default = String(value);
                                }
                            "
                        >
                            <span class="text-xs text-muted-foreground">Sell</span>
                            <span class="text-xs text-muted-foreground">Choice</span>
                            <span class="text-xs text-muted-foreground">Extra / month</span>
                            <span class="text-xs text-muted-foreground">Default</span>

                            <template v-for="(choice, index) in option.choices" :key="choice.value">
                                <Checkbox
                                    :model-value="choiceTerms(option, choice.value)?.is_offered"
                                    :aria-label="`Sell ${choice.label}`"
                                    @update:model-value="(sold) => sell(option, choice.value, sold === true)"
                                />
                                <span
                                    :class="[
                                        'flex min-w-0 items-center gap-2 py-1 text-sm',
                                        !choiceTerms(option, choice.value)?.is_offered && 'text-muted-foreground',
                                    ]"
                                >
                                    <Badge v-if="switchState(option, index)" variant="outline">{{
                                        switchState(option, index)
                                    }}</Badge>
                                    <span class="truncate">{{ choice.label }}</span>
                                    <code
                                        v-if="choice.value.toLowerCase() !== choice.label.toLowerCase()"
                                        class="hidden truncate font-mono text-xs text-muted-foreground sm:inline"
                                        >{{ choice.value }}</code
                                    >
                                </span>
                                <div class="grid content-start gap-1">
                                    <Input
                                        :model-value="choiceTerms(option, choice.value)?.price_per_month ?? ''"
                                        inputmode="decimal"
                                        placeholder="0"
                                        class="h-8"
                                        :disabled="!choiceTerms(option, choice.value)?.is_offered"
                                        :aria-label="`Extra credits per month for ${choice.label}`"
                                        :aria-invalid="!!choiceError(option, choice.value)"
                                        @update:model-value="
                                            (price) => {
                                                const entry = choiceTerms(option, choice.value);
                                                if (entry) entry.price_per_month = String(price);
                                            }
                                        "
                                    />
                                </div>
                                <RadioGroupItem
                                    :value="choice.value"
                                    :disabled="!choiceTerms(option, choice.value)?.is_offered"
                                    :aria-label="`Make ${choice.label} the default`"
                                    class="justify-self-center"
                                />
                                <InputError
                                    v-if="choiceError(option, choice.value)"
                                    class="col-span-4"
                                    :message="choiceError(option, choice.value)"
                                />
                            </template>
                        </RadioGroup>
                        <InputError :message="error(option, 'choices')" />
                        <InputError :message="error(option, 'default')" />
                    </div>
                    <p v-else class="text-sm text-muted-foreground">
                        Not offered. Servers get the template's default, {{ defaultLabel(option) }}.
                    </p>
                    <InputError :message="error(option, 'env_key')" />
                </li>
            </ul>
        </CardContent>
    </Card>
</template>
