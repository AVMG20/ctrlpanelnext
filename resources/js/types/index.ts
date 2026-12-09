import type { Component } from 'vue';

/** Integer thousandths of a credit (1 credit = 1000 units). Never do float math on it. */
export type Credits = number;

export type ThemePreset = 'violet' | 'emerald' | 'crimson' | 'amber' | 'ocean';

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

export interface AdminColumn {
    key: string;
    label: string;
    format?: (value: unknown, row: Record<string, unknown>) => string;
}

/** A product option as the admin's product page edits it. */
export interface AdminProductOption {
    id: number;
    name: string;
    description: string | null;
    kind: OptionKind;
    env_key: string;
    is_required: boolean;
    sort_order: number;
    values: AdminOptionValue[];
}

export interface AdminOptionValue {
    id: number;
    label: string;
    value: string;
    price_per_month: Credits;
    price_per_month_formatted: string;
    is_default: boolean;
    sort_order: number;
}

export interface TemplateVariableChoice {
    key: string;
    label: string;
}
