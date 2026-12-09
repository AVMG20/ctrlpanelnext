# CtrlPanel Next

CtrlPanel Next is a credit-based game server store, billing system, and game server panel that runs game servers as Docker containers on the host it is installed on. It is a full-stack Laravel for Rust application with an Inertia v3 + Vue 3 + TypeScript + Tailwind v4 + shadcn-vue frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`): migrations, auth guard, the `smtp` mailer, error statuses, routing, and middleware.
- `src/routes/web.rs` — Only delegates. Each area owns its route file: `store.rs` (public storefront), `auth.rs`, `dashboard.rs` (dashboard + account), `servers.rs`, `billing.rs`, `checkout.rs`, `admin.rs` (mounted under `/admin` behind `Authenticate` + `ensure_admin`). Add routes to your area's file, not to `web.rs`.
- `src/http/handlers/<area>/` — Resource-style handlers mirroring the route files: `store` (+ `categories`, `products`), `auth/{sessions,registrations,password_reset_links,new_passwords}`, `dashboard`, `account`, `servers` (+ one sub-resource module per server tab: `files`, `backups`, `network`, `startup`, `settings`), `billing`, `checkout`, `admin/*`.
- `src/http/middleware/` — `HandleInertiaRequests` (shared props: `name`, `branding`, `auth.user`, `notifications.unread_count`, `status`; also sets the title template and favicon from branding) and `ensure_admin`.
- `src/models/` — One file per model with its enums, policy, and factory: `User` (+ `AdminPolicy`), `Category`, `Product`, `ProductOption`/`ProductOptionValue`, `Addon`, `GameTemplate`, `Server` (+ `ServerPolicy`), `Allocation`, `Backup`, `CreditTransaction`, `Notification`, `Setting`. `Limits` is the shared resource-limits embed used by `Product` and `Server`.
- `src/billing/` — Money and billing: `Credits`, `pricing` (quotes and pro-rated costs), `ledger` (the only writer of balances), and the prepaid hourly engine: `servers` (start, settle, cancel, suspend, unsuspend, terminate), `balance` (affordability, burn rate, adding credits), and `run` (the every-minute billing run, also `laravel billing:run`).
- `src/runtime/` — The Docker game server runtime (empty module, documented in `mod.rs`).
- `src/settings.rs` — Typed settings groups (`Branding`, `StoreContent`, `Billing`, `Network`, `Docker`).
- `src/notifications/` — Notifications plus the `Database` dashboard channel.
- `src/support/` — Custom drivers (`smtp` mail transport).
- `src/config/` — Configuration sections (`database.rs`, `mail.rs` for SMTP, `services.rs`, `cors.rs`).
- `src/console/` — Console commands and the schedule. `src/events/` & `src/listeners/` — Events and listeners.
- `database/migrations/` — Migrations (schema builder only, portable between SQLite and PostgreSQL). `database/seeders/` — Idempotent demo seed (`games.rs` holds the declarative catalog).
- `resources/js/` — Vue frontend: `pages/`, `layouts/` (`StoreLayout`, `AuthLayout`, `AppLayout`, `AdminLayout`, `ServerLayout`), `components/` (app components) and `components/ui/` (shadcn-vue), `types/`, `lib/`. Theme tokens and presets live in `resources/css/app.css`.
- `tests/` — Feature and direct tests (`#[laravel::test]`).

## Domain Rules

- **Money:** credits are `Credits` (an `i64` newtype) in thousandths of a credit everywhere: balances, prices, and the ledger. Never use floats. Serialize as integer units and send a `*_formatted` string (`Credits::formatted()`, e.g. `"12.345"`) for display.
- **Prices are monthly**; a billing month is 730 hours. Quote with `billing::pricing::quote(&product, &[OptionChoice], &[AddonChoice]) -> Result<Quote, PricingError>`. Charge time with `pricing::prorated_cost(monthly, seconds)` / `pricing::amount_due(monthly, elapsed_seconds, already_charged)` so repeated settlements never drift.
- **Ledger:** `credit_transactions` is the append-only source of truth; `users.balance` is a cache. Change balances only through `billing::ledger::record` (may go negative) or `billing::ledger::spend` (fails with `InsufficientCredits`, a 402). Never `update!` a balance or `create!` a `CreditTransaction` directly. `ledger::is_balanced(&user)` checks the invariant.
- **Billing:** servers are prepaid an hour ahead. Call `billing::can_afford(&user, &quote)` before a purchase and `billing::start(&mut server)` inside the checkout transaction; cancel with `billing::cancel(&mut server, at)` (refunds unused prepaid time, `billing::preview_cancellation` shows it first). Never write `billed_until`, `billing_started_at`, or a server's suspended/terminated status yourself. Credit deposits through `billing::add_credits` so suspended servers resume. Billing emits `ServerSuspended`, `ServerUnsuspended`, `ServerCancelled`, and `ServerTerminated` (`src/events/billing.rs`) for the runtime to act on.
- **Servers** are addressed by `uuid` in URLs (`#[model(route_key = "uuid")]`); authorize with `ServerPolicy` (others get a 404). A server snapshots its limits, price, environment, and configuration at purchase; container power state is runtime state from Docker, never a stored status.
- **Game templates** are data: variables are `TemplateVariable`s whose defaults may use `{{memory_mb}}`, `{{heap_mb}}`, `{{disk_mb}}`, `{{cpu_percent}}`, `{{port}}`, `{{server_name}}`; resolve them with `GameTemplate::environment(&chosen, &EnvironmentContext)`. Product options write their value to the template variable named by `env_key`.
- **Settings:** `Setting::get::<Branding>()` / `Setting::put(&branding)`. Add a group by implementing `SettingGroup` with `#[serde(default)]`.
- **Notifications:** write a `#[notification]` impl with `mail` and/or `#[via(Database)] fn database(&self, user: &User) -> DatabaseMessage`; the bell's unread count is shared automatically.
- **Flash toasts:** `inertia::flash("success" | "error" | "warning" | "info", "message")?`.
- **Theme:** tokens and the `violet`/`emerald`/`crimson`/`amber`/`ocean` presets (via `data-theme` on `<html>`, chosen by `Branding::theme`) live in `resources/css/app.css`. Never hardcode colors in `components/ui/*`; toast and tooltip colors are deliberately set by unlayered rules in `app.css`.
- **Database:** SQLite is the default and tests run on it; every migration and query must also run on PostgreSQL (`TEST_DATABASE_URL=postgres://… cargo test`, as CI does). Use the schema builder and portable SQL only.

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`); on PostgreSQL: `TEST_DATABASE_URL=postgres://postgres@127.0.0.1/ctrlpanel_test cargo test`
- Seed the demo store: `laravel db:seed` (idempotent; logins `admin@example.com` / `demo@example.com`, password `password`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + Vue 3 + TypeScript + shadcn-vue pages, layouts, forms, shared props, theme tokens, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
