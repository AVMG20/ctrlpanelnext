---
name: inertia-frontend
description: Builds Inertia v3, Vue 3, TypeScript, shadcn-vue, and Tailwind v4 frontend pages, layouts, and forms in this Laravel for Rust application. Use when creating or editing files under resources/js/, resources/css/, resources/views/, or wiring Inertia responses and shared props.
---

# Inertia Frontend (Vue 3 + TypeScript + shadcn-vue + Vite Plus)

Consult `<docs>/inertia.md` (via `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`) for the server-side Inertia API (rendering, deferred/live props, flash data, error pages, SSR, testing). For client-side Inertia v3 APIs (`@inertiajs/vue3`, `<Form>`, `useForm`, persistent layouts, manual visits) use https://inertiajs.com/docs/v3 and pick the **Vue** tab; server examples there are Laravel PHP, so always check the installed `<docs>/inertia.md` for the Rust API.

## Layout

| Path | What it holds |
| --- | --- |
| `resources/js/app.ts` | Inertia entry. `@inertiajs/vite` injects the page resolver (`./pages/**/*.vue`) and builds the SSR bundle from this file. |
| `resources/js/pages/` | Page components: `inertia::render("Servers/Index", ..)` → `pages/Servers/Index.vue`. `Error.vue` renders error pages. |
| `resources/js/layouts/` | `StoreLayout` (public storefront), `AuthLayout` (login/register/reset), `AppLayout` (customer dashboard, sidebar), `AdminLayout` (admin sidebar), `ServerLayout` (per-server header + tabs, nested in `AppLayout`). |
| `resources/js/components/` | App components (`AppLogo`, `BalancePill`, `NotificationBell`, `UserMenu`, `ThemeToggle`, `EmptyState`, `PageHeader`, `ServerStatusBadge`, `ProductCard`, `PaginationLinks`, `DataTable` (typed columns, cell slots, search, filters, sorting), `RowLink` (a row's whole-row link), `InputError`, `SidebarNav`, `AppToaster`). |
| `resources/js/components/ui/` | shadcn-vue components (generated; see below). |
| `resources/js/lib/` | `utils.ts` (`cn`), `credits.ts` (`formatCredits`, `formatMemory`, `formatCpu`), `navigation.ts` (`isActive`), `appearance.ts` (dark/light), `flash.ts` (flash → toast). |
| `resources/js/types/` | `index.ts` (shared types), `inertia.d.ts` (types `usePage().props` and `flash`), `vue-shim.d.ts`. |
| `resources/css/app.css` | Tailwind v4 entry and **all** theme tokens. |
| `resources/views/app.html` | Root view (MiniJinja). Sets `class="dark"` and `data-theme` from `page.props.branding.theme`. |
| `src/http/middleware/handle_inertia_requests.rs` | Shared props. |

Put shared types in `resources/js/types/index.ts`; keep types used by one page in that page. `<script setup>` can't export, so put exported interfaces in `types/`.

## Pages and layouts

- Every page is `<script setup lang="ts">` with typed `defineProps<{ .. }>()` matching the Rust `props! { .. }` payload exactly (snake_case keys).
- Apply a persistent layout with `defineOptions({ layout: AppLayout })`. Server pages nest: `defineOptions({ layout: [AppLayout, ServerLayout] })`. `ServerLayout` reads the `server: ServerSummary` prop, so every `Server/*` page must receive it.
- Every layout renders `<AppToaster />` once. Don't add another toaster.
- Store pages may pass `categories: { name, slug }[]`; `StoreLayout` turns them into nav links.
- Frontend URLs used by the scaffold: `/`, `/store/{category}`, `/store/{category}/{product}`, `/checkout/{product}`, `/dashboard`, `/servers`, `/servers/{uuid}[/files|/backups|/network|/startup|/settings]`, `/billing`, `/account`, `/admin[/users|/categories|/products|/addons|/game-templates|/servers|/allocations|/settings]`, `/login`, `/register`, `/logout` (POST), `/forgot-password`, `/reset-password`.

## Shared props and types

`usePage().props` is typed through `types/inertia.d.ts` (`InertiaConfig.sharedPageProps = SharedProps`):

```ts
{ name, branding: { store_name, logo_url, icon_url, favicon_url, theme }, auth: { user: AuthUser | null }, notifications: { unread_count }, status }
```

Treat shared props as possibly missing on `Error.vue` (use `?.`). `Paginator<T>` mirrors the Rust paginator JSON (`data`, `links`, `current_page`, ...); render links with `PaginationLinks`.

## Money (credits)

Credits are integers in thousandths (1 credit = 1000 units), typed `Credits`. Never do float math on them. Display either the `*_formatted` string the backend sends or `formatCredits(units)` (`12345` → `"12.345"`, `-1500` → `"-1.500"`). Client-side totals are display estimates only; the server's quote is authoritative.

## Flash messages and toasts

Flash from Rust with one of four keys and a string: `inertia::flash("success", "Server created.")?` (also `"error"`, `"warning"`, `"info"`). `lib/flash.ts` (registered once in `app.ts`) turns them into vue-sonner toasts. Session `status` (set with `Redirect::with("status", ..)`) arrives as the shared `status` prop; auth pages render it inline.

## Forms and links

- Use `<Link>` from `@inertiajs/vue3` for every internal link; `method="post" as="button"` (or `router.post`) for non-GET actions.
- Prefer `<Form action="/x" method="post" v-slot="{ errors, processing }">` with named inputs; show errors with `<InputError :message="errors.field" />`. Use `useForm` only when you need programmatic state.
- shadcn `Input`/`Checkbox` forward `name`, so they work inside `<Form>`.
- Deferred props: wrap with `<Deferred data="stats"><template #fallback><Skeleton /></template>..</Deferred>` and handle `undefined`.
- Admin-authored HTML (`content_before`, `content_after`, store header/footer) is rendered with `v-html` inside `class="store-content"`.

## Theme

All colors are CSS variables in `resources/css/app.css`, mapped to Tailwind with `@theme inline` (`bg-primary`, `text-muted-foreground`, `bg-success/10`, `text-warning`, `bg-sidebar`, ...). Tokens: shadcn v4 set plus `--success`, `--warning`, `--info` (+ `-foreground`), `--tooltip`, `--tooltip-foreground`, `--glow`. Fonts: `font-sans` (Inter), `font-heading` (Space Grotesk; `h1`–`h4` use it), `font-mono`. Utilities: `glow-primary`, `text-gradient-primary`, `bg-hero-gradient`, `bg-grid`.

- Dark is the default (`class="dark"` on `<html>`); light mode removes it. `useAppearance()` toggles and persists in `localStorage`.
- Presets via `data-theme` on `<html>`: `violet` (default), `emerald`, `crimson`, `amber`, `ocean`. A preset only overrides accent tokens (`--primary`, `--ring`, `--accent`, `--glow`, `--chart-1`, `--sidebar-primary`, ...) in both modes. The backend picks the preset from the `branding` setting. To add a preset, add a `[data-theme='x']` block and a `.dark[data-theme='x']` block in the same order as the existing ones, and add it to the `ThemePreset` type.
- Never hardcode colors (`bg-zinc-900`, hex values) in pages; use tokens.

## shadcn-vue components

`components.json` targets `resources/js/components/ui` (style new-york, icons from `@lucide/vue`, the maintained successor of `lucide-vue-next`). Add components with:

```sh
npx shadcn-vue@latest add <name> --yes && npm run ui:fix && npm run check:fix
```

`ui:fix` rewrites the CLI's broken `from "cn"` import to `@/lib/utils`. Treat `ui/` as generated: don't put colors or app behavior in it. Toast (sonner) and tooltip colors are set by **unlayered** rules at the end of `app.css` (unlayered CSS beats Tailwind utilities and the inline sonner variables), and `AppToaster.vue` sets position, `rich-colors`, `close-button`, and the theme, so regenerating `ui/sonner` or `ui/tooltip` can't reset them. Change toast/tooltip colors only in `app.css`.

## Tailwind v4

- Configure tokens in `app.css` with `@theme` (no `tailwind.config.js`).
- Avoid deprecated v3 utilities (`bg-opacity-*` → `bg-primary/50`, `flex-shrink-*` → `shrink-*`, `flex-grow-*` → `grow-*`), and prefer `gap-*` over margins between siblings.
- Use `tabular-nums` for numbers that update or align (balances, prices, resource usage).

## SSR

`npm run build:ssr` builds `bootstrap/ssr/app.js` from `app.ts` (the Inertia Vite plugin wraps it). Keep initial server and client renders identical: guard `window`, `document`, and `localStorage` access (see `lib/appearance.ts`), and pass times and locale-sensitive values from Rust props when they must match.

## Verification

```sh
npm run types:check   # vue-tsc --noEmit
npm run check         # Vite Plus format + lint + type-aware checks
npm run check:fix     # format and autofix
npm run build         # production client build
npm run build:ssr     # client + SSR build
```

If frontend changes don't show up or you hit a Vite manifest error, run `npm run build` (or keep `npm run dev` running).
