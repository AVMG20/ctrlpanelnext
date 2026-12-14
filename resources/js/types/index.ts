import type { Component } from 'vue';

/** Integer thousandths of a credit (1 credit = 1000 units). Never do float math on it. */
export type Credits = number;

export type ThemePreset = 'ember' | 'violet' | 'emerald' | 'crimson' | 'amber' | 'ocean';

export interface AuthUser {
    id: number;
    name: string;
    email: string;
    is_admin: boolean;
    balance: Credits;
    balance_formatted: string;
}

export interface Branding {
    store_name: string;
    logo_url: string | null;
    icon_url: string | null;
    favicon_url: string;
    theme: ThemePreset;
}

export interface SharedProps {
    name: string;
    branding: Branding;
    auth: { user: AuthUser | null };
    notifications: { unread_count: number; recent: AppNotification[] };
    status: string | null;
    /** A public demo: one-click sign-in, demo accounts that can't be changed, a daily reset. */
    demo: boolean;
}

export interface FlashMessages {
    success?: string;
    error?: string;
    info?: string;
    warning?: string;
}

export interface PaginatorLink {
    url: string | null;
    label: string;
    page?: number | null;
    active: boolean;
}

export interface Paginator<T> {
    current_page: number;
    data: T[];
    first_page_url: string;
    from: number | null;
    last_page: number;
    last_page_url: string;
    links: PaginatorLink[];
    next_page_url: string | null;
    path: string;
    per_page: number;
    prev_page_url: string | null;
    to: number | null;
    total: number;
}

export type ServerStatus =
    | 'installing'
    | 'install_failed'
    | 'active'
    | 'suspended'
    | 'cancelled'
    | 'deleting'
    | 'terminated';

export type SuspensionReason = 'insufficient_credits' | 'admin';

export type NotificationLevel = 'info' | 'success' | 'warning' | 'danger';

export interface AppNotification {
    id: number;
    kind: string;
    level: NotificationLevel;
    title: string;
    body: string | null;
    url: string | null;
    read_at: string | null;
    created_at: string;
}

export type TransactionKind = 'deposit' | 'admin_adjustment' | 'purchase' | 'setup_fee' | 'server_charge' | 'refund';

/** A credit ledger entry as the billing pages list it. */
export interface LedgerEntry {
    id: number;
    amount: Credits;
    amount_formatted: string;
    balance_after_formatted: string;
    kind: TransactionKind;
    description: string;
    server: string | null;
    created_at: string;
}

export interface ServerSummary {
    uuid: string;
    name: string;
    status: ServerStatus;
    game: string;
    product: string;
    memory_mb: number;
    cpu_percent: number;
    disk_mb: number;
    suspension_reason: 'insufficient_credits' | 'admin' | null;
    /** `host:port` players connect to; only on the server page. */
    address: string | null;
}

export interface CategorySummary {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    icon: string | null;
    image_url: string | null;
    products_count: number;
    price_from: Credits | null;
    price_from_formatted: string | null;
}

export interface ProductCard {
    id: number;
    name: string;
    slug: string;
    short_description: string | null;
    badge: string | null;
    price_per_month: Credits;
    price_per_month_formatted: string;
    price_per_hour_formatted: string;
    memory_mb: number;
    cpu_percent: number;
    disk_mb: number;
    ports: number;
    backups: number;
    in_stock: boolean;
    category_slug: string;
    category_name: string;
    category_icon: string | null;
}

/** Admin-authored, server-sanitized HTML shown on every storefront page. */
export interface StoreContent {
    header_html: string | null;
    footer_html: string | null;
}

/** Set on a storefront page rendered from an admin's unpublished draft. */
export interface DraftPreview {
    edit_url: string;
}

/** What a customer configured on a product page: option id → value id, and addon id → quantity. */
export interface Selection {
    options: Record<number, number>;
    addons: Record<number, number>;
}

export interface Limits {
    memory_mb: number;
    cpu_percent: number;
    disk_mb: number;
    swap_mb: number;
    port_limit: number;
    backup_limit: number;
    database_limit: number | null;
}

export interface QuoteLine {
    label: string;
    detail: string | null;
    monthly: Credits;
    monthly_formatted: string;
}

/** The server's quote for a configured product (`store::QuoteSummary`). */
export interface QuoteSummary {
    monthly: Credits;
    monthly_formatted: string;
    hourly: Credits;
    hourly_formatted: string;
    setup_fee: Credits;
    setup_fee_formatted: string;
    limits: Limits;
    lines: QuoteLine[];
}

export type AddonResource = 'ports' | 'backups';

/** How a product offers an addon: a switch for one unit, or a quantity stepper. */
export type AddonDisplay = 'toggle' | 'quantity';

/** How the order page shows an option. A toggle switches between its first (off) and second (on) value. */
export type OptionKind = 'select' | 'radio' | 'toggle';

export interface NavItem {
    title: string;
    href: string;
    icon: Component;
    exact?: boolean;
}

/** A column of a `DataTable`: its cell renders the row's `key` field unless a `#cell-<key>` slot is given. */
export interface DataTableColumn<T> {
    key: string;
    label: string;
    /** Keep the header for screen readers only, e.g. for an actions column. */
    srOnly?: boolean;
    align?: 'start' | 'end';
    /** The one column that takes the free width; every other column shrinks to its content. */
    grow?: boolean;
    /** Hide the column below this breakpoint. */
    hideBelow?: 'sm' | 'md' | 'lg' | 'xl';
    /** Makes the column sortable by this value. */
    sort?: (row: T) => string | number | null;
    class?: string;
}

/** One of a game template's order options, which every product on the template inherits. */
export interface TemplateOrderOption {
    key: string;
    label: string;
    hint: string | null;
    /** Every product offers it; otherwise a product may leave it out and servers get the default. */
    required: boolean;
    display: OptionKind;
    default: string;
    choices: { value: string; label: string }[];
}

/** How a product sells one order option. Surcharges are credits as typed; empty means none. */
export interface OptionTerms {
    env_key: string;
    is_offered: boolean;
    default: string | null;
    choices: { value: string; is_offered: boolean; price_per_month: string | null }[];
}
