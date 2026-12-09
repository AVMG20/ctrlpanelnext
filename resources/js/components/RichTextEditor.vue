<script setup lang="ts">
import {
    AlignCenter,
    AlignJustify,
    AlignLeft,
    AlignRight,
    Bold,
    Code,
    Heading2,
    Heading3,
    ImagePlus,
    Italic,
    Link as LinkIcon,
    List,
    ListOrdered,
    Minus,
    Quote,
    Redo2,
    Strikethrough,
    Underline,
    Undo2,
    Unlink,
} from '@lucide/vue';
import { Extension } from '@tiptap/core';
import Image from '@tiptap/extension-image';
import { Placeholder } from '@tiptap/extensions';
import StarterKit from '@tiptap/starter-kit';
import { EditorContent, useEditor } from '@tiptap/vue-3';
import type { Component } from 'vue';
import { onBeforeUnmount, ref, watch } from 'vue';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Separator } from '@/components/ui/separator';
import { cn } from '@/lib/utils';

const props = defineProps<{ id?: string; placeholder?: string; invalid?: boolean }>();
const model = defineModel<string | null>({ default: null });

type Alignment = 'left' | 'center' | 'right' | 'justify';

// Spelled out so Tailwind sees them; the server's sanitizer allows exactly these classes...
const alignmentClasses: Record<Alignment, string> = {
    left: 'text-left',
    center: 'text-center',
    right: 'text-right',
    justify: 'text-justify',
};

/** Paragraph and heading alignment, stored as a class because the sanitizer strips inline styles. */
const TextAlign = Extension.create({
    name: 'textAlignClass',
    addGlobalAttributes() {
        return [
            {
                types: ['heading', 'paragraph'],
                attributes: {
                    textAlign: {
                        default: null,
                        parseHTML: (element: HTMLElement) =>
                            (Object.keys(alignmentClasses) as Alignment[]).find((alignment) =>
                                element.classList.contains(alignmentClasses[alignment]),
                            ) ?? null,
                        renderHTML: (attributes: { textAlign?: Alignment | null }) =>
                            attributes.textAlign ? { class: alignmentClasses[attributes.textAlign] } : {},
                    },
                },
            },
        ];
    },
});

const editor = useEditor({
    content: model.value ?? '',
    extensions: [
        StarterKit.configure({
            heading: { levels: [2, 3, 4] },
            codeBlock: false,
            link: { openOnClick: false, defaultProtocol: 'https', protocols: ['http', 'https', 'mailto'] },
        }),
        Image,
        TextAlign,
        Placeholder.configure({ placeholder: props.placeholder ?? 'Write something…' }),
    ],
    editorProps: {
        attributes: {
            class: 'store-content min-h-36 px-3 py-2.5 focus:outline-none',
            ...(props.id ? { id: props.id } : {}),
        },
    },
    onUpdate: ({ editor }) => {
        model.value = editor.isEmpty ? null : editor.getHTML();
    },
});

watch(model, (value) => {
    const current = editor.value;

    if (current && (value ?? '') !== (current.isEmpty ? '' : current.getHTML())) {
        current.commands.setContent(value ?? '', { emitUpdate: false });
    }
});

onBeforeUnmount(() => editor.value?.destroy());

interface Tool {
    label: string;
    icon: Component;
    isActive?: () => boolean;
    run: () => void;
}

function chain() {
    return editor.value!.chain().focus();
}

function align(alignment: Alignment) {
    chain()
        .updateAttributes('paragraph', { textAlign: alignment })
        .updateAttributes('heading', { textAlign: alignment })
        .run();
}

const groups: Tool[][] = [
    [
        {
            label: 'Heading',
            icon: Heading2,
            isActive: () => is('heading', { level: 2 }),
            run: () => chain().toggleHeading({ level: 2 }).run(),
        },
        {
            label: 'Subheading',
            icon: Heading3,
            isActive: () => is('heading', { level: 3 }),
            run: () => chain().toggleHeading({ level: 3 }).run(),
        },
    ],
    [
        { label: 'Bold', icon: Bold, isActive: () => is('bold'), run: () => chain().toggleBold().run() },
        { label: 'Italic', icon: Italic, isActive: () => is('italic'), run: () => chain().toggleItalic().run() },
        {
            label: 'Underline',
            icon: Underline,
            isActive: () => is('underline'),
            run: () => chain().toggleUnderline().run(),
        },
        {
            label: 'Strikethrough',
            icon: Strikethrough,
            isActive: () => is('strike'),
            run: () => chain().toggleStrike().run(),
        },
        { label: 'Code', icon: Code, isActive: () => is('code'), run: () => chain().toggleCode().run() },
    ],
    [
        {
            label: 'Bulleted list',
            icon: List,
            isActive: () => is('bulletList'),
            run: () => chain().toggleBulletList().run(),
        },
        {
            label: 'Numbered list',
            icon: ListOrdered,
            isActive: () => is('orderedList'),
            run: () => chain().toggleOrderedList().run(),
        },
        { label: 'Quote', icon: Quote, isActive: () => is('blockquote'), run: () => chain().toggleBlockquote().run() },
        { label: 'Divider', icon: Minus, run: () => chain().setHorizontalRule().run() },
    ],
    [
        { label: 'Align left', icon: AlignLeft, isActive: () => is({ textAlign: 'left' }), run: () => align('left') },
        {
            label: 'Align center',
            icon: AlignCenter,
            isActive: () => is({ textAlign: 'center' }),
            run: () => align('center'),
        },
        {
            label: 'Align right',
            icon: AlignRight,
            isActive: () => is({ textAlign: 'right' }),
            run: () => align('right'),
        },
        {
            label: 'Justify',
            icon: AlignJustify,
            isActive: () => is({ textAlign: 'justify' }),
            run: () => align('justify'),
        },
    ],
];

function is(nameOrAttributes: string | Record<string, unknown>, attributes?: Record<string, unknown>): boolean {
    if (!editor.value) {
        return false;
    }

    return typeof nameOrAttributes === 'string'
        ? editor.value.isActive(nameOrAttributes, attributes)
        : editor.value.isActive(nameOrAttributes);
}

const linkOpen = ref(false);
const linkUrl = ref('');
const imageOpen = ref(false);
const imageUrl = ref('');

function openLink(open: boolean) {
    linkOpen.value = open;
    if (open) {
        linkUrl.value = (editor.value?.getAttributes('link').href as string | undefined) ?? '';
    }
}

function applyLink() {
    const url = linkUrl.value.trim();

    if (url === '') {
        chain().extendMarkRange('link').unsetLink().run();
    } else {
        chain().extendMarkRange('link').setLink({ href: url }).run();
    }

    linkOpen.value = false;
}

function insertImage() {
    const url = imageUrl.value.trim();

    if (url !== '') {
        chain().setImage({ src: url }).run();
    }

    imageUrl.value = '';
    imageOpen.value = false;
}
</script>

<template>
    <div
        :class="
            cn(
                'overflow-hidden rounded-md border border-input bg-transparent shadow-xs transition-[color,box-shadow] focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50 dark:bg-input/30',
                invalid && 'border-destructive ring-destructive/20',
            )
        "
    >
        <div
            v-if="editor"
            role="toolbar"
            aria-label="Formatting"
            class="flex flex-wrap items-center gap-0.5 border-b bg-muted/40 p-1"
        >
            <template v-for="(group, index) in groups" :key="index">
                <Separator v-if="index > 0" orientation="vertical" class="mx-1 data-[orientation=vertical]:h-5" />
                <Button
                    v-for="tool in group"
                    :key="tool.label"
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    :aria-label="tool.label"
                    :title="tool.label"
                    :aria-pressed="tool.isActive?.() ?? undefined"
                    :class="tool.isActive?.() && 'bg-accent text-accent-foreground'"
                    @click="tool.run"
                >
                    <component :is="tool.icon" />
                </Button>
            </template>

            <Separator orientation="vertical" class="mx-1 data-[orientation=vertical]:h-5" />

            <Popover :open="linkOpen" @update:open="openLink">
                <PopoverTrigger as-child>
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon-sm"
                        aria-label="Link"
                        title="Link"
                        :aria-pressed="is('link')"
                        :class="is('link') && 'bg-accent text-accent-foreground'"
                    >
                        <LinkIcon />
                    </Button>
                </PopoverTrigger>
                <PopoverContent class="w-80" align="start">
                    <form class="flex gap-2" @submit.prevent="applyLink">
                        <Input v-model="linkUrl" type="url" placeholder="https://…" aria-label="Link URL" autofocus />
                        <Button type="submit" size="sm">Apply</Button>
                    </form>
                </PopoverContent>
            </Popover>
            <Button
                v-if="is('link')"
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label="Remove link"
                title="Remove link"
                @click="chain().extendMarkRange('link').unsetLink().run()"
            >
                <Unlink />
            </Button>

            <Popover v-model:open="imageOpen">
                <PopoverTrigger as-child>
                    <Button type="button" variant="ghost" size="icon-sm" aria-label="Image" title="Image">
                        <ImagePlus />
                    </Button>
                </PopoverTrigger>
                <PopoverContent class="w-80" align="start">
                    <form class="flex gap-2" @submit.prevent="insertImage">
                        <Input
                            v-model="imageUrl"
                            type="url"
                            placeholder="https://…/image.png"
                            aria-label="Image URL"
                            autofocus
                        />
                        <Button type="submit" size="sm">Insert</Button>
                    </form>
                </PopoverContent>
            </Popover>

            <div class="ml-auto flex items-center gap-0.5">
                <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    aria-label="Undo"
                    title="Undo"
                    :disabled="!editor?.can().undo()"
                    @click="chain().undo().run()"
                >
                    <Undo2 />
                </Button>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    aria-label="Redo"
                    title="Redo"
                    :disabled="!editor?.can().redo()"
                    @click="chain().redo().run()"
                >
                    <Redo2 />
                </Button>
            </div>
        </div>
        <EditorContent :editor="editor" class="rich-text-editor" />
    </div>
</template>
