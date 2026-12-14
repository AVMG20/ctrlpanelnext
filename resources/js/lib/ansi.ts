/** A run of console text with the theme classes its ANSI styling maps to. */
export interface AnsiSpan {
    text: string;
    classes: string;
}

interface Style {
    color: string;
    background: string;
    bold: boolean;
    dim: boolean;
    italic: boolean;
    underline: boolean;
}

// ANSI colors map to theme tokens so consoles follow the active preset and light/dark mode...
const colors: Record<number, string> = {
    0: 'text-muted-foreground',
    1: 'text-destructive',
    2: 'text-success',
    3: 'text-warning',
    4: 'text-info',
    5: 'text-primary',
    6: 'text-info',
    7: 'text-foreground',
};

const backgrounds: Record<number, string> = {
    1: 'bg-destructive/20',
    2: 'bg-success/20',
    3: 'bg-warning/20',
    4: 'bg-info/20',
    5: 'bg-primary/20',
    6: 'bg-info/20',
};

const plain = (): Style => ({ color: '', background: '', bold: false, dim: false, italic: false, underline: false });

// SGR sequences carry styling; every other escape (cursor moves, titles, OSC links) is dropped...
// eslint-disable-next-line no-control-regex -- matching control characters is the point here
const escapes = /\x1b\[([0-9;?]*)([A-Za-z])|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-_]|[\x00-\x08\x0b-\x1f\x7f]/g;

/** Splits a console line into styled spans. The text is never interpreted as HTML. */
export function ansiToSpans(line: string): AnsiSpan[] {
    const spans: AnsiSpan[] = [];
    let style = plain();
    let cursor = 0;

    const push = (text: string) => {
        if (text !== '') {
            spans.push({ text, classes: classesOf(style) });
        }
    };

    for (const match of line.matchAll(escapes)) {
        push(line.slice(cursor, match.index));
        cursor = (match.index ?? 0) + match[0].length;

        if (match[2] === 'm') {
            style = applySgr(style, match[1]);
        }
    }

    push(line.slice(cursor));

    return spans;
}

function applySgr(current: Style, parameters: string): Style {
    const codes = parameters === '' ? [0] : parameters.split(';').map((code) => Number.parseInt(code, 10) || 0);
    let style = { ...current };

    for (let index = 0; index < codes.length; index++) {
        const code = codes[index];

        if (code === 0) style = plain();
        else if (code === 1) style.bold = true;
        else if (code === 2) style.dim = true;
        else if (code === 3) style.italic = true;
        else if (code === 4) style.underline = true;
        else if (code === 22) style = { ...style, bold: false, dim: false };
        else if (code === 23) style.italic = false;
        else if (code === 24) style.underline = false;
        else if (code >= 30 && code <= 37) style.color = colors[code - 30];
        else if (code >= 90 && code <= 97) style.color = colors[code - 90];
        else if (code === 39) style.color = '';
        else if (code >= 40 && code <= 47) style.background = backgrounds[code - 40] ?? '';
        else if (code >= 100 && code <= 107) style.background = backgrounds[code - 100] ?? '';
        else if (code === 49) style.background = '';
        else if (code === 38 || code === 48) {
            // 256-color and truecolor values have no theme token, so they're skipped...
            index += codes[index + 1] === 5 ? 2 : 4;
        }
    }

    return style;
}

function classesOf(style: Style): string {
    return [
        style.color,
        style.background,
        style.bold ? 'font-semibold' : '',
        style.dim ? 'opacity-70' : '',
        style.italic ? 'italic' : '',
        style.underline ? 'underline' : '',
    ]
        .filter(Boolean)
        .join(' ');
}
