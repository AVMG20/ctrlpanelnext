import {
    File as FileIcon,
    FileArchive,
    FileCode,
    FileCog,
    FileImage,
    FileText,
    Folder,
    Link2,
    type LucideIcon,
} from '@lucide/vue';

export type EntryKind = 'file' | 'directory' | 'symlink';

/** One entry of a server folder, as `runtime::files::Entry` serializes it. */
export interface FileEntry {
    name: string;
    path: string;
    kind: EntryKind;
    size: number;
    mode: number;
    modified_at: string | null;
}

/** A file waiting for, or going through, an upload. */
export interface QueuedUpload {
    id: number;
    file: File;
    directory: string;
    /** 0 to 100. */
    progress: number;
    status: 'queued' | 'uploading' | 'done' | 'failed';
    error: string | null;
}

const archives = ['.zip', '.tar.gz', '.tgz'];
const binary = new Set([
    'jar',
    'class',
    'dat',
    'dat_old',
    'mca',
    'mcr',
    'nbt',
    'db',
    'sqlite',
    'so',
    'dll',
    'exe',
    'bin',
    'gz',
    'zip',
    'tgz',
    'xz',
    'bz2',
    '7z',
    'rar',
    'png',
    'jpg',
    'jpeg',
    'gif',
    'webp',
    'ico',
    'ogg',
    'mp3',
    'wav',
    'pak',
    'pck',
]);
const code = new Set(['js', 'ts', 'json', 'json5', 'lua', 'py', 'sh', 'xml', 'html', 'css', 'toml', 'sk', 'cs']);
const config = new Set(['properties', 'yml', 'yaml', 'cfg', 'conf', 'ini', 'env', 'toml']);
const images = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'ico']);

function extension(name: string): string {
    const dot = name.lastIndexOf('.');

    return dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
}

export function isArchive(name: string): boolean {
    const lower = name.toLowerCase();

    return archives.some((suffix) => lower.endsWith(suffix));
}

/** Whether a file is worth opening in the text editor: not a known binary format and within the editor's limit. */
export function isEditable(entry: FileEntry, limitBytes: number): boolean {
    return entry.kind === 'file' && entry.size <= limitBytes && !binary.has(extension(entry.name));
}

export function entryIcon(entry: FileEntry): LucideIcon {
    if (entry.kind === 'directory') {
        return Folder;
    }

    if (entry.kind === 'symlink') {
        return Link2;
    }

    const kind = extension(entry.name);

    if (isArchive(entry.name) || kind === 'jar') {
        return FileArchive;
    }

    if (images.has(kind)) {
        return FileImage;
    }

    if (config.has(kind)) {
        return FileCog;
    }

    if (code.has(kind)) {
        return FileCode;
    }

    return kind === 'txt' || kind === 'log' || kind === 'md' ? FileText : FileIcon;
}

/** 1536 → "1.5 KB". Uses binary units, like the disk limit. */
export function formatBytes(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }

    const units = ['KB', 'MB', 'GB', 'TB'];
    let value = bytes / 1024;
    let unit = 0;

    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }

    return `${value >= 100 ? Math.round(value) : Number(value.toFixed(1))} ${units[unit]}`;
}

/** The folder a path is in: "world/region/r.0.0.mca" → "world/region". */
export function parentOf(path: string): string {
    const slash = path.lastIndexOf('/');

    return slash === -1 ? '' : path.slice(0, slash);
}

export function joinPath(directory: string, name: string): string {
    const clean = name.trim().replace(/^\/+/, '');

    return directory === '' ? clean : `${directory}/${clean}`;
}

/** The URL of a server's folder in the file manager. */
export function folderUrl(uuid: string, directory: string): string {
    return directory === ''
        ? `/servers/${uuid}/files`
        : `/servers/${uuid}/files?directory=${encodeURIComponent(directory)}`;
}

export function editorUrl(uuid: string, path: string): string {
    return `/servers/${uuid}/files/edit?path=${encodeURIComponent(path)}`;
}

export function downloadUrl(uuid: string, path: string): string {
    return `/servers/${uuid}/files/downloads?path=${encodeURIComponent(path)}`;
}
