<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { ArrowRight, Clock, Gamepad2, LayoutGrid, Zap } from '@lucide/vue';
import { computed, ref } from 'vue';

import CategoryIcon from '@/components/CategoryIcon.vue';
import EmptyState from '@/components/EmptyState.vue';
import ProductCard from '@/components/ProductCard.vue';
import { Button } from '@/components/ui/button';
import StoreLayout from '@/layouts/StoreLayout.vue';
import { cn } from '@/lib/utils';
import type { CategorySummary, ProductCard as ProductCardData } from '@/types';

defineOptions({ layout: StoreLayout });

const props = defineProps<{ categories: CategorySummary[]; featured: ProductCardData[] }>();

const page = usePage();
const user = computed(() => page.props.auth?.user ?? null);
const firstCategory = computed(() => props.categories[0] ?? null);

/** The game whose art fills the screen: the row under the pointer or keyboard focus, else the first. */
const active = ref(0);
const shown = computed(() => props.categories[active.value] ?? firstCategory.value);

const highlights = [
    { icon: Zap, title: 'Online in minutes', text: 'Your server installs itself right after checkout.' },
    { icon: Clock, title: 'Billed by the hour', text: 'Credits are charged hourly, so you only pay while it exists.' },
    { icon: Gamepad2, title: 'Full control', text: 'Console, files, backups and startup settings in one panel.' },
];
</script>

<template>
    <section class="shell pt-12 pb-20 lg:pt-16">
        <div class="grid gap-6 lg:grid-cols-12 lg:items-end lg:gap-8">
            <h1 class="display-line text-display-s lg:col-span-7">Launch your next world in minutes.</h1>
            <div class="flex flex-col gap-6 lg:col-span-5 lg:pb-1">
                <p class="max-w-[44ch] text-lead text-secondary-foreground">
                    Game servers billed by the hour: pick a plan and start playing.
                </p>
                <div class="flex flex-wrap items-center gap-x-6 gap-y-3">
                    <Button v-if="featured.length > 0" variant="press" size="xl" as-child>
                        <a href="#featured">Compare featured plans <ArrowRight /></a>
                    </Button>
                    <Button v-if="user" variant="press-quiet" size="xl" as-child>
                        <Link href="/dashboard">Open dashboard</Link>
                    </Button>
                    <Link
                        v-else-if="firstCategory"
                        :href="`/store/${firstCategory.slug}`"
                        class="font-bold underline decoration-answer decoration-2 underline-offset-4 hover:decoration-primary max-sm:hidden"
                        >See {{ firstCategory.name }} plans</Link
                    >
                </div>
            </div>
        </div>

        <div
            v-if="categories.length > 0"
            id="games"
            class="mt-12 grid scroll-mt-24 gap-8 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]"
        >
            <ul class="flex flex-col border-t-2" aria-label="Games">
                <li
                    v-for="(category, index) in categories"
                    :key="category.id"
                    class="border-b"
                    @mouseenter="active = index"
                    @focusin="active = index"
                >
                    <Link
                        :href="`/store/${category.slug}`"
                        :class="
                            cn(
                                'group grid min-h-18 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-4 border-l-2 border-l-transparent px-3 py-3 outline-offset-0 transition-colors duration-(--dur-micro) ease-out',
                                index === active ? 'border-l-primary bg-secondary' : 'hover:bg-secondary',
                            )
                        "
                    >
                        <CategoryIcon :icon="category.icon" class="size-10 rounded-sm" />
                        <span class="min-w-0">
                            <span class="line-clamp-2 block text-lg leading-tight font-black">{{ category.name }}</span>
                            <span class="block text-sm text-muted-foreground">
                                {{ category.products_count }} {{ category.products_count === 1 ? 'plan' : 'plans' }}
                            </span>
                        </span>
                        <span
                            v-if="category.price_from_formatted"
                            class="text-right text-sm leading-tight text-muted-foreground"
                        >
                            from
                            <span class="block text-base font-black text-foreground tabular-nums"
                                >{{ category.price_from_formatted }} credits&nbsp;/&nbsp;mo</span
                            >
                        </span>
                    </Link>
                </li>
            </ul>

            <figure
                v-if="shown"
                class="screen relative order-first m-0 aspect-video lg:aspect-[16/9.5] overflow-hidden rounded-lg border-2 bg-secondary lg:order-none"
            >
                <img
                    v-if="shown.image_url"
                    :key="shown.image_url"
                    :src="shown.image_url"
                    alt=""
                    width="1600"
                    height="900"
                    fetchpriority="high"
                    class="absolute inset-0 size-full object-cover"
                />
                <CategoryIcon
                    v-else
                    :icon="shown.icon"
                    class="absolute inset-0 m-auto size-32 rounded-lg border-2 border-current"
                />
                <figcaption
                    class="absolute inset-x-0 bottom-0 z-2 flex flex-wrap items-end justify-between gap-x-6 gap-y-2 bg-linear-to-t from-background via-background/80 to-transparent px-6 pt-20 pb-5"
                >
                    <span class="min-w-0">
                        <span class="block text-title font-black">{{ shown.name }}</span>
                        <span
                            v-if="shown.description"
                            class="mt-1 line-clamp-1 block text-sm text-secondary-foreground"
                        >
                            {{ shown.description }}
                        </span>
                    </span>
                    <span v-if="shown.price_from_formatted" class="flex items-baseline gap-2">
                        <span class="figure text-figure">{{ shown.price_from_formatted }}</span>
                        <span class="text-sm font-bold">credits / month</span>
                    </span>
                </figcaption>
            </figure>
        </div>

        <EmptyState
            v-if="categories.length === 0 && featured.length === 0"
            :icon="LayoutGrid"
            title="The store is being stocked"
            description="No plans are available yet. Check back soon, or ask the store owner when new games are coming."
            class="mt-12"
        />
    </section>

    <section aria-label="How it works" class="border-y-2 bg-card py-24">
        <dl class="shell flex flex-col">
            <div
                v-for="item in highlights"
                :key="item.title"
                class="grid gap-2 border-b py-8 first:pt-0 last:border-0 last:pb-0 md:grid-cols-12 md:items-baseline md:gap-8"
            >
                <dt class="flex items-center gap-3 text-title leading-tight font-black md:col-span-5">
                    <component :is="item.icon" class="size-6 shrink-0 self-center text-primary" aria-hidden="true" />
                    {{ item.title }}
                </dt>
                <dd class="text-lead text-secondary-foreground md:col-span-7">{{ item.text }}</dd>
            </div>
        </dl>
    </section>

    <section v-if="featured.length > 0" id="featured" class="shell scroll-mt-24 pt-30" aria-labelledby="featured-title">
        <div class="grid gap-4 md:grid-cols-12 md:items-end md:gap-8">
            <h2 id="featured-title" class="text-section font-black tracking-tight md:col-span-6">Featured plans</h2>
            <p class="text-lead text-secondary-foreground md:col-span-6 md:justify-self-end md:text-right">
                Our most popular servers, ready to deploy.
            </p>
        </div>
        <div class="mt-14 grid gap-8 md:grid-cols-2 lg:grid-cols-3">
            <ProductCard v-for="product in featured" :key="product.id" :product="product" show-game />
        </div>
    </section>
</template>
