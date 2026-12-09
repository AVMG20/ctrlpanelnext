/** Whether `href` is the current page, or (unless `exact`) one of its sub-pages. */
export function isActive(currentUrl: string, href: string, exact = false): boolean {
    const path = currentUrl.split('?')[0].split('#')[0];

    if (exact || href === '/') {
        return path === href;
    }

    return path === href || path.startsWith(`${href}/`);
}
