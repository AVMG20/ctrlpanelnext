import type { Selection } from '@/types';

/**
 * The query string the server reads as a `Selection`: `options[<option id>]=<value id>` and
 * `addons[<addon id>]=<quantity>`. Addons with a quantity of 0 are left out.
 */
export function selectionQuery(selection: Selection): string {
    const params = new URLSearchParams();

    for (const [option, value] of Object.entries(selection.options)) {
        params.append(`options[${option}]`, String(value));
    }

    for (const [addon, quantity] of Object.entries(selection.addons)) {
        if (quantity > 0) {
            params.append(`addons[${addon}]`, String(quantity));
        }
    }

    return params.toString();
}

/** The checkout page for a product configured with `selection`. */
export function checkoutUrl(productSlug: string, selection: Selection): string {
    const query = selectionQuery(selection);

    return `/checkout/${productSlug}${query === '' ? '' : `?${query}`}`;
}
