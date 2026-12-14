type Method = 'POST' | 'PUT' | 'DELETE';

/** Sends a JSON request to the app the way Inertia does, with the CSRF token from the `XSRF-TOKEN` cookie. Resolves with the response's JSON (if any) and rejects with the server's message on errors. */
export async function sendJson<T = void>(method: Method, url: string, body: unknown): Promise<T> {
    return send<T>(method, url, { 'Content-Type': 'application/json' }, JSON.stringify(body));
}

/** Sends a body exactly as given, such as a file's text. */
export async function sendText(method: Method, url: string, text: string): Promise<void> {
    return send<void>(method, url, { 'Content-Type': 'text/plain; charset=utf-8' }, text);
}

/** Uploads a multipart form, reporting the share sent so far (0 to 1). `fetch` can't report upload progress, so this uses XHR. */
export function uploadForm(url: string, form: FormData, onProgress: (share: number) => void): Promise<void> {
    return new Promise((resolve, reject) => {
        const request = new XMLHttpRequest();

        request.open('POST', url);
        request.withCredentials = true;
        request.setRequestHeader('Accept', 'application/json');
        request.setRequestHeader('X-Requested-With', 'XMLHttpRequest');
        request.setRequestHeader('X-XSRF-TOKEN', xsrfToken());

        request.upload.addEventListener('progress', (event) => {
            if (event.lengthComputable) {
                onProgress(event.loaded / event.total);
            }
        });
        request.addEventListener('load', () => {
            if (request.status >= 200 && request.status < 300) {
                resolve();
                return;
            }

            reject(new Error(messageFrom(parse(request.responseText), request.status)));
        });
        request.addEventListener('error', () => reject(new Error('The upload was interrupted.')));

        request.send(form);
    });
}

async function send<T>(method: Method, url: string, headers: Record<string, string>, body: string): Promise<T> {
    const response = await fetch(url, {
        method,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': xsrfToken(),
            ...headers,
        },
        body,
    });

    const payload = parse(await response.text());

    if (response.ok) {
        return payload as T;
    }

    throw new Error(messageFrom(payload, response.status));
}

function parse(text: string): unknown {
    try {
        return text === '' ? undefined : JSON.parse(text);
    } catch {
        return undefined;
    }
}

function messageFrom(payload: unknown, status: number): string {
    const message = (payload as { message?: unknown } | undefined)?.message;

    if (typeof message === 'string' && message !== '') {
        return message;
    }

    if (status === 413) {
        return 'That is larger than the server accepts.';
    }

    return status === 429 ? 'Slow down a little.' : 'Something went wrong.';
}

function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}
