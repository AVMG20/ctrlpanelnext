# CtrlPanel Next: Product and Technical Specification

This is the reference for what CtrlPanel Next must do. The product owner and the engineering lead use it to decide what is needed, what is done, and what is left.

- **Status baseline:** `main` at `312ce52` (2026-12-09), plus the work known to be in flight on branches.
- **Status legend:** ✅ done on `main` · 🚧 in progress (on a branch, or partly on `main`) · ⬜ planned, not started.
- **Requirement IDs** (`STORE-3`, `BILL-7`, …) are stable. Refer to them in tasks, commits, and reviews. Add new IDs at the end of a section; never renumber.
- **Maintenance:** whoever merges a feature updates the status of the requirements it touches in the same change.
- Where the code and this document disagree, the section says so explicitly under "Gap". Sections 1 to 14 describe the target; a ✅ means the target is met.

## Contents

1. [Overview and goals](#1-overview-and-goals)
2. [Personas](#2-personas)
3. [Glossary](#3-glossary)
4. [Architecture and stack](#4-architecture-and-stack)
5. [Functional requirements](#5-functional-requirements)
6. [Data model](#6-data-model)
7. [Billing rules and worked examples](#7-billing-rules-and-worked-examples)
8. [Security requirements](#8-security-requirements)
9. [Non-functional requirements](#9-non-functional-requirements)
10. [Admin permissions matrix](#10-admin-permissions-matrix)
11. [Roadmap and build process](#11-roadmap-and-build-process)
12. [Out of scope](#12-out-of-scope)
13. [Open questions](#13-open-questions)

---

## 1. Overview and goals

### 1.1 What it is

CtrlPanel Next is the next version of [ctrlpanel.gg](https://ctrlpanel.gg). The old CtrlPanel was a credit-based billing layer on top of Pterodactyl. CtrlPanel Next no longer depends on Pterodactyl: it is a store, a billing system, and its own game server panel in one application.

It has three parts:

1. **Store.** A public storefront where an operator sells game server plans, organised in categories, with per-product configuration and upsells.
2. **Billing.** Credit-based, prepaid hourly billing backed by an append-only ledger.
3. **Game server panel.** A Pterodactyl-style manager (console, files, backups, network, startup, settings) that runs each game server as a hardened Docker container.

In this version, game servers run on the same host the panel is installed on. A remote node daemon is a later path (see section 12).

### 1.2 Goals

| # | Goal |
|---|------|
| G1 | One application an operator installs on one host to sell and run game servers, with no second system to install. |
| G2 | Billing that customers can verify: monthly prices, hourly prepaid charges, exact pro-rating, exact refunds, every credit accounted for in a ledger. |
| G3 | Game servers isolated well enough that a customer who controls a container cannot reach the host, the panel, or other customers' servers. |
| G4 | Base configurations for popular games (Minecraft Java and Bedrock, Valheim, Terraria/tModLoader, Palworld) that work after seeding, defined as data, not code. |
| G5 | A storefront and panel with a gaming look that stays clean and professional, consistent on every page. |
| G6 | Deployable as a single binary with SQLite, and equally correct on PostgreSQL. |
| G7 | A codebase that serious operators can fork: small, direct, well tested, with no decorative features. |

### 1.3 Non-goals for this version

Payment gateways, multi-host nodes, and a public API are not part of this version. Section 12 lists everything that is out of scope.

---

## 2. Personas

| Persona | Who | Needs | Access |
|---------|-----|-------|--------|
| **Guest** | A visitor who is not logged in. | Browse categories and plans, configure a product, see the exact price, start a checkout. | Storefront and auth pages only. |
| **Customer** | A registered user without staff rights. | Buy servers with credits, manage them (console, files, backups, …), watch balance and burn rate, cancel with a fair refund, get warned before running out. | Dashboard, own servers, billing, notifications, account. Never another customer's data. |
| **Staff** | A user the owner added to the admin area with a permission set. | Do one job (support, catalog, infrastructure) without access to the rest. | The admin areas their permissions grant (section 10). |
| **Owner** | The operator who installed the panel. | Everything staff can do, plus managing staff and their permissions. | Everything. At least one owner always exists. |
| **Operator (forker)** | A hosting company adapting the project. | Readable code, typed settings, theme tokens, documented security model. | The source. Branding is deliberately simple because this persona changes the code instead. |

"Users" in the admin area means staff and owners. "Customers" means everyone else. (See ADMIN-2; today both are one list.)

---

## 3. Glossary

| Term | Meaning |
|------|---------|
| **Credit** | The store's currency. Stored as an integer number of thousandths (`1 credit = 1000 units`). Never a float. |
| **Unit** | One thousandth of a credit; the smallest amount the system can charge or refund. |
| **Ledger** | The `credit_transactions` table: append-only, the source of truth for every balance. |
| **Balance** | `users.balance`: a cache of the sum of the user's ledger entries, written only by the ledger. |
| **Billing month** | Exactly 730 hours (2,628,000 seconds). All prices are per billing month. |
| **Billing run** | (a) A server's continuous billed period starting at `billing_started_at`; a new run starts after each unsuspension. (b) The scheduled job that settles all servers every minute. Context makes clear which. |
| **Settle** | Charge every prepaid hour a server has started but not yet paid. |
| **Prepaid** | A server is always paid until `billed_until`, at most one hour ahead. |
| **Burn rate** | The sum of the monthly prices of a customer's billable servers. |
| **Runway** | How long the balance lasts at the current burn rate. |
| **Category** | A storefront grouping of products, usually one game. |
| **Product** (plan, package) | A sellable server plan: a game template, resource limits, a monthly price, an optional setup fee. |
| **Product option** | A choice the customer makes before install that cannot sensibly be changed in-game, such as server software or version. Writes its value to a template variable. |
| **Addon** (upsell) | A priced extra bought per unit on top of a product, such as an extra backup slot or port. |
| **Quote** | The server-computed price and limits for one product with one selection of options and addons. |
| **Selection** | The option values and addon quantities a customer picked, carried in the query string. |
| **Game template** ("egg") | A data-driven definition of how to run a game: image, variables, ports, stop command, data path. |
| **Template variable** | One environment variable a game image reads, with a default that may use placeholders. |
| **Allocation** | One host `ip:port`. Unassigned allocations form the pool new servers draw from. |
| **Limits** | A server's resources: memory, CPU (100 = one core), disk, swap, ports, backup slots, databases. |
| **Server** | A purchased game server. Snapshots its limits, price, environment, and configuration at purchase. |
| **Server status** | Stored lifecycle state: `installing`, `install_failed`, `active`, `suspended`, `cancelled`, `deleting`, `terminated`. |
| **Power state** | Whether the container is running. Read from Docker, never stored. |
| **Suspension** | A server stopped and not billed. Reason is `insufficient_credits` (resumes on top-up) or `admin` (never resumes by itself). |
| **Grace period** | Days a server suspended for unpaid credits is kept before termination. |
| **Termination** | The end of a server after the grace period: container and data are removed. |
| **Runtime** | The module (`src/runtime/`) that talks to Docker. |
| **Node** | The Docker host. In this version, the panel's own host. |

---

## 4. Architecture and stack

| Layer | Choice | Notes |
|-------|--------|-------|
| Backend | Laravel for Rust (`laravel-rust`) | Single binary. Check the installed version's docs before using an API (see `AGENTS.md`). |
| Frontend | Inertia v3, Vue 3, TypeScript, Tailwind v4, shadcn-vue (reka-ui) | The React scaffolding has been removed. |
| Rich text | Tiptap in the admin, `ammonia` sanitizer on the server | |
| Database | SQLite (default) and PostgreSQL | Every migration and query runs on both. CI tests both. |
| Queue, cache, sessions | Database drivers by default | No Redis required. |
| Mail | SMTP transport (`src/support/smtp.rs`); Mailpit on `127.0.0.1:1025` in development | `MAIL_MAILER=log` writes mail to the log. |
| Game servers | Docker Engine on the panel host | The panel is the only Docker client. |
| Scheduler | Framework schedule; the billing run fires every minute, without overlap, on one runner | Also `laravel billing:run`. |

Code layout, domain rules, and conventions are in `AGENTS.md` and are binding. The main module boundaries:

- `src/billing/` is the only code that changes balances or billing state on a server.
- `src/runtime/` is the only code that talks to Docker or touches server files on disk.
- Billing and runtime communicate through events (`src/events/billing.rs`): billing changes stored state and emits; the runtime reacts.
- `src/store/` owns selection validation and rich text sanitizing.

---

## 5. Functional requirements

Each requirement has an ID, a status, and acceptance criteria (AC). An AC is a behaviour a test or a reviewer can check.

### 5.1 Authentication and accounts (AUTH)

| ID | Requirement | Status |
|----|-------------|--------|
| AUTH-1 | Register with name, email, and password. | ✅ |
| AUTH-2 | Log in and log out with a session; "remember me". | ✅ |
| AUTH-3 | Request a password reset link by email and set a new password with it. | ✅ |
| AUTH-4 | After login or registration started from checkout, return the user to the same checkout with the same selection. | ⬜ |
| AUTH-5 | Account settings: change name, email, password. | ⬜ (page is a placeholder) |
| AUTH-6 | Email verification. | ⬜ (column exists; policy undecided, see Q1) |
| AUTH-7 | Rate limit login, registration, and password reset. | ⬜ |

AC:

- AUTH-1/2: emails are stored lowercase and unique; logged-in users are redirected away from the auth pages.
- AUTH-3: the response does not reveal whether an email is registered.
- AUTH-4: a guest who presses "Order" on a configured product, then registers, lands on checkout with the identical selection and quote.
- AUTH-5: changing the password requires the current password; changing the email requires it to be unique.

### 5.2 Storefront (STORE)

Public, no login needed.

| ID | Requirement | Status |
|----|-------------|--------|
| STORE-1 | Home page lists visible categories and featured products, in admin-defined order. | ✅ |
| STORE-2 | Category page (`/store/{category}`) shows the category's visible products as cards with specs (RAM, CPU, disk, ports, backups), price per month, badge, and stock state. | ✅ |
| STORE-3 | Admin-authored rich HTML before and after the product cards of a category, before and after a product's configurator, and a store-wide header and footer block. | ✅ |
| STORE-4 | Product page (`/store/{category}/{product}`) is a configurator: the customer picks option values and addon quantities and sees a quote. | ✅ |
| STORE-5 | The quote always comes from the server. The page reloads the quote with the selection in the query string (`?options[<option id>]=<value id>&addons[<addon id>]=<quantity>`); the client never computes a price. | ✅ |
| STORE-6 | Quote shows monthly price, hourly price, setup fee, resulting limits, and one line per plan, option, and addon. | ✅ |
| STORE-7 | Options display as select or radio, per option. | ✅ |
| STORE-8 | Options can also display as a toggle (two-value options). | ✅ (display comes from the template's `order_option`) |
| STORE-9 | Addons display as a toggle (max quantity 1) or a quantity stepper, configured per product. | 🚧 (product-config rework) |
| STORE-10 | Hidden categories and products return 404 to the public. Admins can preview them, with a visible "preview" marker. | ✅ |
| STORE-11 | Out-of-stock products are shown as such and cannot be ordered. | ✅ (display and validation) |
| STORE-12 | Each page sets its title and description; the store name, logo, favicon, and theme come from branding. | ✅ |
| STORE-13 | Only options that must be decided before install are offered. No options a player can change in-game or in the panel (difficulty, game mode, max players, MOTD). | ✅ (products can only offer their template's order options) |
| STORE-14 | No RAM, CPU, or disk upsells. Addons raise only ports and backup slots. | 🚧 (seed and `AddonResource` still include memory, disk, CPU) |

AC:

- STORE-4/5: an invalid selection (unknown option, value from another product, addon not offered, quantity over the maximum) shows a message, and the page falls back to the default selection. Ordering with it is rejected with 422.
- STORE-4: an option left out of the selection uses its default value; a required option with no default and no choice produces "Choose a value for {option}".
- STORE-3: rendered HTML contains no `<script>`, `<style>`, event handler attributes, or `javascript:` URLs, whatever the admin or an attacker submitted (see SEC-20).
- STORE-10: a guest requesting a hidden product gets 404, not 403.
- STORE-13/14: after the rework, `laravel db:seed` produces no difficulty, game mode, or player-count options and no memory, disk, or CPU addons.

**Gap.** The demo seed currently has "Difficulty", "Game mode", and "Max players" options and "+1 GB RAM" / "+10 GB disk" addons. The product-config rework removes them.

### 5.3 Demo catalog (SEED)

| ID | Requirement | Status |
|----|-------------|--------|
| SEED-1 | `laravel db:seed` is idempotent and creates a working demo store. | ✅ |
| SEED-2 | Five games, three tiers each: Minecraft Java, Minecraft Bedrock, Valheim, Terraria (tModLoader), Palworld. | ✅ |
| SEED-3 | Each game has a template on a maintained community image with a correct stop command, ready pattern, port, protocol, and data path. | ✅ (Minecraft: Java Edition verified on a real container; the other four not yet) |
| SEED-4 | Options per game follow STORE-13. Target set below. | ✅ (inherited from the templates; the seed only offers Bedrock's version and Valheim's BepInEx, +0.5) |
| SEED-5 | Addons: "Extra backup slot" and "Extra port" only. | 🚧 |
| SEED-6 | Original generated artwork (WebP) for every game. No official logos, key art, or other third-party IP. | ✅ |
| SEED-7 | Demo users: `admin@example.com` (1,000 credits) and `demo@example.com` (50 credits), password `password`, credited through the ledger. | ✅ |
| SEED-8 | The allocation pool is filled from the `Network` settings port range (default 25565 to 25665). | ✅ |

Target options after the rework (SEED-4):

| Game | Image | Options (display) |
|------|-------|-------------------|
| Minecraft: Java Edition | `itzg/minecraft-server` (Java 21/17/8 variants) | Server software: Paper, Purpur, Spigot, Vanilla, Fabric, Forge (radio) · Minecraft version (select) · modpack where the image supports it |
| Minecraft: Bedrock Edition | Bedrock community image | Version (select) |
| Valheim | Valheim community image | Mod framework: Vanilla / BepInEx (toggle or radio) |
| Terraria (tModLoader) | tModLoader community image | World size: Small / Medium / Large (radio; fixed at world creation) |
| Palworld | Palworld community image | None required |

### 5.4 Checkout (CHK)

Credits only. No payment gateways in this version.

| ID | Requirement | Status |
|----|-------------|--------|
| CHK-1 | Checkout page for a product and selection: shows the configuration, the quote (monthly, hourly, setup fee), the amount charged now, the customer's balance, and the balance afterwards. | ✅ |
| CHK-2 | A guest can start checkout, register or log in, and come back to it with the selection intact (AUTH-4). | ⬜ |
| CHK-3 | The customer names the server (default: product name). | ✅ |
| CHK-4 | Placing the order re-validates the selection with `Offer::resolve` and re-quotes on the server. A stale or tampered selection is rejected with 422. | ✅ |
| CHK-5 | Affordability is checked with `billing::can_afford`: balance ≥ setup fee + first hour + `minimum_balance_hours` of running cost. Too little gives 402 and a message stating the shortfall. | ✅ |
| CHK-6 | One database transaction creates the server (snapshotting limits, price, environment, configuration, image), charges the setup fee, starts billing (`billing::start`, first hour), decrements stock if limited, and assigns allocations. Any failure rolls everything back. | ✅ (stock decrements, D5) |
| CHK-7 | After commit, an install job is queued and the customer is redirected to the server's console, which shows install progress. | ✅ |
| CHK-8 | Double submission cannot create two servers or two charges. | ✅ (per-form order key) |
| CHK-9 | If no free allocation exists for the required ports, the order fails with a clear message and nothing is charged. | ✅ |
| CHK-10 | Products whose terms require consent (Minecraft EULA) show the notice at checkout. | ⬜ |

AC:

- CHK-4: the price charged equals the price a fresh `quote` returns at submission time, even if the product page was opened before an admin changed the price.
- CHK-6: after a successful order, `ledger::is_balanced(&user)` is true, the server has `billing_started_at` and `billed_until = billing_started_at + 1 hour`, and the ledger has one `server_charge` entry (plus one `setup_fee` entry if the fee is above zero).
- CHK-6: an order that fails at any step leaves no server row, no ledger entry, no stock change, and no claimed allocation.
- CHK-8: two concurrent submissions of the same form result in at most one server.

### 5.5 Billing (BILL)

The rules and worked examples are in section 7. This table tracks the features.

| ID | Requirement | Status |
|----|-------------|--------|
| BILL-1 | Credits are integer thousandths everywhere (`Credits`, an `i64` newtype). No floats. | ✅ |
| BILL-2 | Append-only ledger with a cached balance, written atomically. `ledger::record` may go negative; `ledger::spend` fails with `InsufficientCredits` (HTTP 402). | ✅ |
| BILL-3 | `ledger::is_balanced` verifies cache = sum of ledger. | ✅ |
| BILL-4 | Monthly prices; billing month of 730 hours; quotes via `pricing::quote`. | ✅ |
| BILL-5 | Prepaid hourly charging with cumulative pro-rating (no drift; 730 hours cost exactly the monthly price). | ✅ |
| BILL-6 | Billing run every minute, idempotent and safe under overlap; catches up after downtime. | ✅ |
| BILL-7 | Cancellation refunds unused prepaid time exactly; preview before confirming. | ✅ |
| BILL-8 | Suspension when an hour cannot be paid; no charge for suspended time. | ✅ |
| BILL-9 | Termination after the grace period; a warning 24 hours before. | ✅ |
| BILL-10 | Automatic resume when credits are added (`billing::add_credits`), oldest suspension first, as far as the balance pays a first hour each. Never for admin suspensions. | ✅ |
| BILL-11 | Low-balance warning when runway drops below `low_balance_warning_hours`, at most once per window; reset when credits are added. | ✅ |
| BILL-12 | Admin suspend and unsuspend (admin suspensions are not terminated by billing and do not auto-resume). | ✅ engine · ⬜ admin UI |
| BILL-13 | Billing settings: grace period (1 to 365 days), low-balance warning window (0 to 720 hours, 0 disables), minimum balance hours (0 to 720). | ✅ |
| BILL-14 | Billing emits `ServerSuspended`, `ServerUnsuspended`, `ServerCancelled`, `ServerTerminated`; the runtime stops, starts, or removes the container in response. | ✅ (listeners in `src/listeners/billing.rs`: suspend stops, cancel and terminate remove the container, data, backups, and ports) |
| BILL-15 | Display credits without trailing zeros (`12.5`, `8`, `0.011`), while `*_formatted` stays the single display source. | ⬜ (`Credits::formatted()` currently prints three decimals, e.g. `12.500`) |
| BILL-16 | Setup fee charged once at purchase as its own ledger entry; not refunded on cancellation. | ✅ |
| BILL-17 | Payment gateways deposit through `billing::add_credits`. | ⬜ (out of scope now; the entry point exists) |

### 5.6 Notifications (NOTIF)

| ID | Requirement | Status |
|----|-------------|--------|
| NOTIF-1 | Two channels: dashboard (database) and email. A notification declares which it uses. | ✅ |
| NOTIF-2 | Bell in the layout with the unread count (shared prop on every page). | ✅ |
| NOTIF-3 | Notifications page: list, mark one read, mark all read. A user can only touch their own (others get 404). | ✅ |
| NOTIF-4 | Low balance warning (balance, hours left). | ✅ |
| NOTIF-5 | Server suspended for unpaid credits (with termination date). | ✅ |
| NOTIF-6 | Termination warning (24 hours before). | ✅ |
| NOTIF-7 | Server terminated. | ✅ |
| NOTIF-8 | Credits added or removed by an admin (amount, new balance, reason). | ✅ |
| NOTIF-9 | Server ready (install finished) and install failed. | ⬜ |
| NOTIF-10 | Server suspended or unsuspended by an admin. | ⬜ |
| NOTIF-11 | Server cancelled (with refund amount). | ⬜ |
| NOTIF-12 | Backup finished or failed. | ⬜ |
| NOTIF-13 | Emails use one branded layout with the store name; sent through the queue. | ✅ |

AC:

- Each warning is claimed in the database before it is sent, so overlapping billing runs send it once.
- A notification links to the page where the customer can act (billing for balance issues, the server for server events).

### 5.7 Customer dashboard (DASH)

| ID | Requirement | Status |
|----|-------------|--------|
| DASH-1 | Dashboard: server count, active servers, balance, monthly spend. | ✅ (basic) |
| DASH-2 | Servers overview: every server that is not being deleted, with game, plan, status, and limits; links to the server manager. | ✅ list (ended servers hidden) · 🚧 live power state and usage in the list |
| DASH-3 | Billing page: balance, burn rate (monthly and hourly), runway and the date the balance runs out, low-balance state. | ✅ |
| DASH-4 | Billing page: per-server cost, paid-until, and the refund a cancellation would give now. | ✅ |
| DASH-5 | Billing page: paginated ledger (25 per page) with kind, description, amount, balance after, and server. | ✅ |
| DASH-6 | Cancel a server from the billing page, with a confirmation showing the refund. | ✅ |
| DASH-7 | Account settings (AUTH-5). | ⬜ |
| DASH-8 | Notifications (NOTIF-2, NOTIF-3). | ✅ |
| DASH-9 | A way to obtain credits. Until gateways exist, a page explaining how (see Q2). | ⬜ |

### 5.8 Server manager (SRV)

Pterodactyl is the reference for scope and behaviour. Every route is under `/servers/{uuid}` and authorised with `ServerPolicy` (non-owners get 404; staff with the servers permission may enter).

Runtime status: the secure Docker runtime (`src/runtime/`) is merged and verified on a real Docker Engine (install, hardened container, ready pattern, console, commands, power, stats). The console tab works; the Files, Backups, Network, Startup, and Settings tabs are placeholders: their runtime functions exist, their HTTP routes and UI do not.

| ID | Requirement | Status |
|----|-------------|--------|
| **Lifecycle** | | |
| SRV-1 | Install: create the data directory, pull the allowed image, create the hardened container, run first start; status `installing` → `active`, or `install_failed` with the error kept. Runs as a queued job. | ✅ |
| SRV-2 | Power actions: start, stop (graceful: the template's stop command or signal, then kill after a timeout), restart, kill. | ✅ |
| SRV-3 | Destroy: remove the container, data, and backups; release allocations. Triggered by cancellation, termination, or admin delete. | ✅ (admin delete UI ⬜) |
| SRV-4 | Suspended servers cannot be started; power actions answer 409. | ✅ |
| SRV-5 | When Docker is unreachable, actions answer 503 "node offline", jobs retry, and no page errors (NFR-9). | ✅ |
| **Console** | | |
| SRV-10 | Live console: recent output on connect (150 lines), then new lines as they arrive, over the panel's own WebSocket (`GET /servers/{uuid}/live`, no separate service). Reconnects resume after the last line received. ANSI colours rendered. | ✅ |
| SRV-11 | Send commands to the server's stdin (over the WebSocket, or `POST /servers/{uuid}/commands`). | ✅ |
| SRV-12 | Live stats: CPU, memory, disk, network, uptime. The page shows the last hour (sampled every 10 s, every second while the page is open); one-minute averages and peaks are kept 14 days. | ✅ |
| SRV-13 | State shown as offline, starting, running, stopping (and node offline, installing, suspended); "running" is detected with the template's ready pattern. | ✅ |
| SRV-14 | Install output is shown in the console while the server installs. | ✅ |
| **Files** | | |
| SRV-20 | Browse directories; create, rename, move, and delete files and directories. | ✅ |
| SRV-21 | Edit text files in the browser (up to 4 MB). | ✅ |
| SRV-22 | Upload (multiple files) and download. | ✅ (uploads up to 512 MB per file) |
| SRV-23 | Compress a selection to an archive and extract an archive. | ✅ |
| SRV-24 | All file operations are confined to the server's data directory and respect its disk limit (SEC-10 to SEC-13). | ✅ |
| **Backups** | | |
| SRV-30 | Create a backup (gzipped tar of the data directory, stored outside it) as a queued job; statuses `pending`, `completed`, `failed`. | ✅ |
| SRV-31 | The number of backups is limited to the server's `backup_limit` (plan plus addon slots). At the limit, creating is refused with a clear message. | ✅ |
| SRV-32 | Restore (checksum verified first; server stopped during restore), download, delete. | ✅ (a server that was running starts again afterwards; while restoring, power actions, file changes, backups, and other restores answer 409; failed backups and restores keep their reason and notify the owner) |
| **Network** | | |
| SRV-40 | Show the server's allocations as `public_host:port` with the primary marked; copy to clipboard. | ✅ |
| SRV-41 | Add allocations from the pool up to `port_limit`; remove non-primary ones; change the primary. | ⬜ (`runtime::allocations` claims the whole `port_limit` at install) |
| **Startup** | | |
| SRV-50 | Show the startup configuration; edit the template variables marked `user_editable`, validated with the variable's rules. Applied on the next start (the container is recreated on every start). | ✅ |
| SRV-51 | Change install-time choices where the template allows it (version, server software, Java image from the template's image list). Applied on next start or reinstall. | ✅ (options per D10 reinstall with files kept) |
| **Settings** | | |
| SRV-60 | Rename the server. | ✅ |
| SRV-61 | Reinstall: wipe or keep files (explicit choice), with confirmation. | ✅ |
| SRV-62 | Link to cancel the server (BILL-7). | ✅ (settings tab, with the refund) |

AC:

- SRV-1: a failed image pull or container create leaves the server `install_failed` with a readable error, and "retry install" is available.
- SRV-2: a stop that outlasts the timeout (default 60 s) ends with the container killed and reported as offline.
- SRV-10: two browser tabs on the same console both receive output from one Docker stream; closing the last tab releases it 30 s later.
- SRV-24: no path input (`..`, absolute path, symlink, archive entry) reads or writes outside the data directory.
- SRV-31: a server with `backup_limit = 3` holding three backups (any status except `failed`) refuses a fourth.
- SRV-51: a customer can select only images listed on the server's template.

### 5.9 Admin area (ADMIN)

Under `/admin`, behind authentication and an access check. All admin pages are excluded from search indexing.

| ID | Requirement | Status |
|----|-------------|--------|
| **General** | | |
| ADMIN-1 | Overview: customers, servers, products, revenue (credits charged); later, node health and recent activity. | ✅ (basic counters) |
| ADMIN-2 | Split people into **Customers** (normal users) and **Users** (staff and owners), with separate lists and navigation entries. | ⬜ (one "Users" list today) |
| ADMIN-3 | Permissions: the owner adds staff and gives each a permission set (section 10). Every admin route and action checks its permission. | ⬜ (`is_admin` boolean today) |
| **Customers** | | |
| ADMIN-10 | List customers with search; open one to see profile, balance, servers, and ledger. | ✅ |
| ADMIN-11 | Edit a customer's name and email. | ✅ |
| ADMIN-12 | Adjust credits (positive or negative, up to three decimals, non-zero, reason required). Goes through `billing::adjust`; the customer is notified; positive amounts resume suspended servers. | ✅ |
| ADMIN-13 | Delete or disable a customer. | ⬜ (see Q14) |
| **Staff users** | | |
| ADMIN-20 | List, invite or create, edit, and remove staff; assign permissions. | ⬜ |
| ADMIN-21 | The last owner cannot be removed or demoted; a user cannot change their own permissions. | ⬜ |
| **Catalog** | | |
| ADMIN-30 | Categories: CRUD, image, icon, visibility, rich content before and after, drag-and-drop order. | ✅ |
| ADMIN-31 | Products: CRUD with category, template, limits, monthly price, setup fee, badge, featured, visibility, stock, rich content, sort order. | ✅ |
| ADMIN-32 | Product options come from the product's game template (its order options). Per product: offer an optional option or not (required ones always), which choices are sold, a monthly surcharge per choice, and the default. Shown as soon as a template is picked, on create and edit, and saved with the product form (and its draft). | ✅ |
| ADMIN-33 | Option display kind includes toggle; addon display (toggle or stepper) set per product. | ✅ (option display comes from the template) |
| ADMIN-34 | Addons: CRUD with resource, amount per unit, monthly price per unit, maximum quantity, active flag, products offered on. | ✅ |
| ADMIN-35 | Addon resources limited to ports and backup slots. | 🚧 |
| ADMIN-36 | Deleting a product that has servers keeps the servers (they hold their own snapshot). | ✅ (`servers.product_id` is nullable) |
| **Infrastructure** | | |
| ADMIN-40 | Game templates: CRUD (image, allowed image list, variables, stop command, ready pattern, port settings, data path, container options, notes, active flag). | ✅ (form, plus import and export of `ctrlpanel-template/1` files; the bundled games are `templates/*.json`) |
| ADMIN-41 | Allocations: view the pool with assignment; add a port range; remove free ports. Assigned ports cannot be removed. | ✅ |
| ADMIN-42 | Servers: list all with owner, game, status; open any server's manager; suspend, unsuspend, delete. | ⬜ (placeholder list) |
| ADMIN-43 | Node status: Docker reachable, version, running containers, disk free. | ⬜ |
| **Settings** | | |
| ADMIN-50 | Billing settings (BILL-13). | ✅ |
| ADMIN-51 | Branding: store name, logo (≤ 2 MB), icon (≤ 1 MB), favicon (≤ 512 KB), theme preset (`violet`, `emerald`, `crimson`, `amber`, `ocean`). Deliberately no more than this. | ✅ |
| ADMIN-52 | Store content: store-wide header and footer rich text. | ✅ |
| ADMIN-53 | Network settings (bind IP, public host, port range) and Docker settings (network name, data and backup paths, runtime limits). | 🚧 (bind IP and public host on the Allocations page; no Docker settings UI) |
| ADMIN-54 | Mail settings stay in the environment (`MAIL_*`), not in the UI. | ✅ |

AC:

- ADMIN-12: an adjustment of `-3` on a balance of `1.000` leaves `-2.000` (admin adjustments may go negative), with one `admin_adjustment` ledger entry and one notification.
- ADMIN-32: terms for a variable that isn't an order option of the template, an unknown choice, an offered option with no sold choice, or a default that isn't sold are rejected with 422. Changing a template (import or seed) updates its products' options at once.
- ADMIN-42: admin suspend calls `billing::suspend(.., Admin)`; the customer is refunded unused prepaid time; adding credits does not resume it.
- ADMIN-3: a staff user without a permission gets 403 on the route and does not see the navigation entry.

### 5.10 Data tables (TABLE)

One reusable table component, built by a dedicated agent, used on every list in the admin area and on customer lists where it helps (ledger, servers).

| ID | Requirement | Status |
|----|-------------|--------|
| TABLE-1 | Server-side pagination, with page size choice. | ⬜ |
| TABLE-2 | Server-side search. | ⬜ (ad hoc search on the users list only) |
| TABLE-3 | Server-side sorting on declared columns. | ⬜ |
| TABLE-4 | Server-side filters (status, category, game, …) per table. | ⬜ |
| TABLE-5 | Column visibility toggle, remembered per table in the browser. | ⬜ |
| TABLE-6 | Row selection with mass actions; every destructive mass action asks for confirmation and states the count. | ⬜ |
| TABLE-7 | Table state (page, search, sort, filters) lives in the query string, so it survives reload and can be shared. | ⬜ |
| TABLE-8 | Empty, loading, and error states; usable on a phone. | ⬜ |

AC:

- Sorting and filtering accept only allow-listed columns; unknown keys are ignored or rejected with 422, never interpolated into SQL.
- A mass action is authorised per row on the server, not just per request.
- The same query runs on SQLite and PostgreSQL.

### 5.11 Look and feel (UI)

| ID | Requirement | Status |
|----|-------------|--------|
| UI-1 | shadcn-vue restyled to a gaming look that stays clean and professional. Theme tokens and presets in `resources/css/app.css`; no hardcoded colours in `components/ui/*`. | ✅ |
| UI-2 | Five layouts: store, auth, app (customer), admin, server. | ✅ |
| UI-3 | Flash toasts for success, error, warning, info. | ✅ |
| UI-4 | Every page gets a second design-polish round after it works. Checkout first: its placeholder looked low quality. | ⬜ |
| UI-5 | A Sonnet agent with browser tooling checks look and feel periodically and reports regressions. | ⬜ |
| UI-6 | Nothing decorative without a purpose. Elements that only look impressive are removed in audits. | ongoing |
| UI-7 | Responsive from 360 px wide; keyboard reachable; visible focus; sufficient contrast in every preset. | 🚧 |

---

## 6. Data model

Tables as of `main`. All have `id`; most have `created_at` / `updated_at`. Money columns are `bigint` units.

| Table | Purpose | Key columns |
|-------|---------|-------------|
| `users` | Customers and staff. | `name`, `email` (unique), `password`, `is_admin`, `balance` (cache), `low_balance_warned_at`, `email_verified_at` |
| `categories` | Storefront groups. | `name`, `slug`, `description`, `icon`, `image_path`, `sort_order`, `is_visible`, `content_before`, `content_after` |
| `game_templates` | Game definitions. | `name`, `slug`, `docker_image`, `docker_images` (JSON list of allowed alternatives), `startup_command`, `stop_command`, `ready_pattern`, `variables` (JSON), `port_env`, `container_port`, `protocol` (`tcp`/`udp`/`tcp_udp`), `data_path`, `run_as_root`, `capabilities` (JSON), `read_only_rootfs`, `console_exec`, `source`, `notes`, `is_active` |
| `products` | Plans. | `category_id`, `game_template_id`, `name`, `slug`, `short_description`, `content_before`, `content_after`, `badge`, limits columns, `price_per_month`, `setup_fee`, `is_visible`, `is_featured`, `stock` (null = unlimited), `sort_order` |
| `product_options` | Configurable choices per product. | `product_id`, `name`, `description`, `kind` (`select`/`radio`), `env_key`, `is_required`, `sort_order` |
| `product_option_values` | Values of an option. | `product_option_id`, `label`, `value`, `price_per_month`, `is_default`, `sort_order` |
| `addons` | Upsells. | `name`, `slug`, `description`, `resource`, `amount`, `price_per_month`, `max_quantity`, `is_active`, `sort_order` |
| `addon_product` (pivot) | Which addons a product offers. | `addon_id`, `product_id` |
| `servers` | Purchased servers. | `uuid` (route key), `user_id`, `product_id` (nullable), `game_template_id`, `name`, `status`, limits columns, `price_per_month`, `environment` (JSON), `configuration` (JSON), `image`, `container_id`, `billing_started_at`, `billed_until`, `suspended_at`, `suspension_reason`, `termination_warned_at`, `cancelled_at` |
| `allocations` | Host ports. | `ip`, `port` (unique together), `server_id` (null = free), `is_primary` |
| `backups` | Server backups. | `uuid`, `server_id`, `name`, `size_bytes`, `status`, `checksum`, `completed_at` |
| `credit_transactions` | The ledger. Append-only. | `user_id`, `amount` (signed), `balance_after`, `kind`, `description`, `server_id`, `meta` (JSON), `created_at` |
| `notifications` | Dashboard notifications. | `user_id`, `kind`, `level`, `title`, `body`, `url`, `read_at` |
| `settings` | One JSON document per settings group. | `key`, `value` |
| framework tables | Sessions, cache, jobs, failed jobs, password reset tokens. | |

**Limits** (embedded as plain columns on `products` and `servers`): `memory_mb`, `cpu_percent` (100 = one core), `disk_mb`, `swap_mb`, `port_limit`, `backup_limit`, `database_limit` (nullable, unused).

**Enums**

| Enum | Values |
|------|--------|
| `ServerStatus` | `installing`, `install_failed`, `active`, `suspended`, `cancelled`, `deleting`, `terminated` |
| `SuspensionReason` | `insufficient_credits`, `admin` |
| `TransactionKind` | `deposit`, `admin_adjustment`, `purchase`, `setup_fee`, `server_charge`, `refund` |
| `OptionKind` | `select`, `radio` (+ `toggle` planned) |
| `AddonResource` | `memory_mb`, `disk_mb`, `cpu_percent`, `ports`, `backups` (to be reduced to `ports`, `backups`; see Q9) |
| `BackupStatus` | `pending`, `completed`, `failed` |
| `NotificationLevel` | `info`, `success`, `warning`, `danger` |
| `ThemePreset` | `violet`, `emerald`, `crimson`, `amber`, `ocean` |

**Settings groups** (`src/settings.rs`)

| Group | Fields (default) |
|-------|------------------|
| `Branding` | `store_name` ("CtrlPanel"), `logo_path`, `icon_path`, `favicon_path`, `theme` (`violet`) |
| `StoreContent` | `header_html`, `footer_html` |
| `Billing` | `grace_period_days` (7), `low_balance_warning_hours` (24), `minimum_balance_hours` (0) |
| `Network` | `bind_ip` (`0.0.0.0`), `public_host` (`127.0.0.1`), `port_range_start` (25565), `port_range_end` (25665) |
| `Docker` | `socket`, `network` (`ctrlpanel`), `data_path` (`storage/app/servers`), `backups_path` (`storage/app/backups`); `runtime_uid`/`runtime_gid` (1000), `pids_limit` (512), `nofile_limit` (32768), `tmpfs_mb` (256), `log_max_size_mb` (10), `log_max_files` (2), `stop_timeout_seconds` (60) |

**Invariants**

| # | Invariant |
|---|-----------|
| I1 | `users.balance` = sum of the user's `credit_transactions.amount`. Only `billing::ledger` writes either. |
| I2 | Ledger rows are never updated or deleted. |
| I3 | A server's limits, price, environment, configuration, and image are snapshots. Later catalog changes do not alter existing servers. |
| I4 | `billed_until`, `billing_started_at`, and the suspended/terminated statuses are written only by `billing`. |
| I5 | An allocation belongs to at most one server; claiming is a conditional update. |
| I6 | Power state is never stored. |
| I7 | Servers are addressed by `uuid` in URLs; sequential IDs are never exposed to customers. |

**Planned schema changes:** staff roles and permissions (section 10); option kind `toggle` and per-product addon display.

---

## 7. Billing rules and worked examples

### 7.1 Rules

| # | Rule |
|---|------|
| R1 | Amounts are integer units (thousandths of a credit). |
| R2 | A price is per billing month of 730 hours = 2,628,000 seconds. There are no daily, weekly, or other periods. |
| R3 | Monthly price of a server = product price + surcharges of chosen option values + (addon unit price × quantity). Fixed at purchase. |
| R4 | Cost of the first `s` seconds of a billing run = `floor(monthly_units × s / 2,628,000)`. |
| R5 | Each hourly charge = cost(up to the end of the hour) − cost(up to the start of the hour). Charges therefore differ by at most one unit between hours and sum exactly to R4. 730 hours cost exactly the monthly price. |
| R6 | The displayed hourly price is cost(3600 s), rounded down. It is informational; charging follows R5. |
| R7 | Servers are prepaid one hour ahead. Purchase charges hour 1. When `billed_until ≤ now`, the billing run charges the next hour and moves `billed_until` forward one hour. After downtime it charges every missed hour. |
| R8 | Statuses `installing`, `install_failed`, and `active` are billable. `suspended`, `cancelled`, `deleting`, and `terminated` are not. |
| R9 | Hourly charges use `ledger::spend` and never take a balance below zero. If the balance cannot pay an hour, the server is suspended with reason `insufficient_credits`. |
| R10 | Refund on cancel or suspend at time `t` (whole seconds) = cost(up to `billed_until`) − cost(up to `t`), if `t < billed_until` and the server is billable; otherwise zero. `billed_until` becomes `t`. |
| R11 | Unsuspending starts a new billing run from now and charges its first hour. |
| R12 | Adding credits (`billing::add_credits`) clears the low-balance marker and resumes servers suspended for `insufficient_credits`, oldest suspension first, while the balance covers each one's first hour. The billing run does the same for balances raised any other way. |
| R13 | A server suspended for `insufficient_credits` is terminated `grace_period_days × 24` hours after `suspended_at`. A warning is sent once when 24 hours or less remain. |
| R14 | Admin suspensions are never terminated by billing and never resume by themselves. An admin can convert an unpaid suspension into an admin suspension. |
| R15 | Low-balance warning: sent when `runway < low_balance_warning_hours`, where `runway_seconds = floor(max(balance, 0) × 2,628,000 / burn_units)`. At most one per window. `0` disables it. |
| R16 | To buy, balance ≥ setup fee + cost of `(1 + minimum_balance_hours)` hours. |
| R17 | Setup fees are charged once and not refunded. |
| R18 | Every charge and refund is a ledger entry linked to its server; hourly charges record the hour (`from`, `to`) in `meta`. |
| R19 | Every billing step claims its work with a conditional update before acting, so concurrent or repeated runs never charge, refund, suspend, or warn twice. |

### 7.2 Worked examples

Prices use the demo catalog: Minecraft "Stone" 8.000 credits/month (8,000 units), "Extra backup slot" 0.500, "Extra port" 0.750.

**Example 1: hourly charges for Stone (8,000 units/month).**

| Hour | Cumulative cost `floor(8000 × h / 730)` | Charge for this hour |
|------|------------------------------------------|----------------------|
| 1 | 10 | 10 (0.010) |
| 2 | 21 | 11 (0.011) |
| 3 | 32 | 11 |
| 4 | 43 | 11 |
| … | … | 10 or 11 |
| 730 | 8,000 | total exactly 8.000 credits |

Displayed hourly price: 0.010.

**Example 2: quote with addons.** Stone + 2 extra backup slots + 1 extra port:
`8.000 + 2 × 0.500 + 0.750 = 9.750` credits/month (9,750 units). Hourly display `floor(9750 / 730) = 13` units (0.013). Limits: backups 3 + 2 = 5, ports 2 + 1 = 3.

**Example 3: required balance (R16).** For the quote in example 2 with no setup fee:

- `minimum_balance_hours = 0`: `floor(9750 × 1 / 730) = 13` units → 0.013 credits.
- `minimum_balance_hours = 24`: `floor(9750 × 25 / 730) = 333` units → 0.333 credits.
- With a 2.000 setup fee and 24 hours: 2.333 credits.

**Example 4: cancel 20 minutes after purchase.** Stone bought at 12:00:00, hour 1 charged: 10 units, `billed_until = 13:00:00`. Cancelled at 12:20:00 (1,200 s):

- cost up to 13:00 = 10; cost up to 12:20 = `floor(8000 × 1200 / 2,628,000) = 3`.
- Refund = 10 − 3 = 7 units (0.007). Net cost of 20 minutes: 0.003 credits.
- Ledger: `server_charge −0.010`, `refund +0.007`.

**Example 5: cancel after 2 h 15 min.** Three hours have been charged (32 units), `billed_until` = start + 3 h. Cancel at 8,100 s:

- cost up to 8,100 s = `floor(8000 × 8100 / 2,628,000) = 24`.
- Refund = 32 − 24 = 8 units (0.008). Net cost: 0.024 credits.

**Example 6: running out of credits.** Balance 0.015, Stone bought at T (assume the purchase threshold allows it):

1. T: hour 1 charged, 10 units. Balance 0.005.
2. T + 1 h: hour 2 costs 11 units; `spend` fails. Server suspended, reason `insufficient_credits`, `suspended_at ≈ T + 1 h`. No refund (nothing prepaid is unused). "Server suspended" notification with the termination date.
3. Grace period 7 days: termination due at `suspended_at + 168 h`. Termination warning sent once 24 hours or less remain (from `suspended_at + 144 h`).
4. Day 3: an admin adds 5 credits through `add_credits`. The server is unsuspended at once: a new billing run starts, 10 units are charged for its first hour, the warning markers are cleared. The suspended time was never billed.
5. Without a top-up: at `suspended_at + 168 h` the server becomes `terminated`, `ServerTerminated` is emitted (the runtime removes container and data), and "Server terminated" is sent.

**Example 7: low-balance warning.** One Stone server (8,000 units/month), warning window 24 hours. Runway in seconds = `balance_units × 2,628,000 / 8,000`. A balance of 264 units gives 86,724 s (over 24 h: no warning). A balance of 263 units gives 86,395 s (under 24 h: warning). So the customer is warned when the balance drops to 0.263 credits or less, and not again for 24 hours unless credits are added in between.

**Example 8: several suspended servers, partial top-up.** Two servers suspended for unpaid credits: A (suspended first, first hour 0.021) and B (first hour 0.010). A top-up brings the balance to 0.025. A resumes (balance 0.004). B stays suspended because 0.004 < 0.010. Order is by suspension time, not by price.

**Example 9: admin suspension.** An admin suspends an active Stone server 30 minutes into a prepaid hour. The customer is refunded the unused half hour (R10), billing stops, and no top-up resumes the server. Only an admin unsuspend does, which starts a new billing run and charges its first hour (failing with 402 if the balance cannot pay it).

---

## 8. Security requirements

`docs/security.md` holds the operator-facing explanation of each control; this section holds the requirements. Container settings were verified on a real container with `cargo test --test docker_integration -- --ignored`.

### 8.1 Container isolation

| ID | Requirement | Status |
|----|-------------|--------|
| SEC-1 | Drop all capabilities (`cap-drop=ALL`). A template may add back named capabilities only from a fixed allowlist, set by an admin. | ✅ |
| SEC-2 | `no-new-privileges` on every container. Never `privileged`. | ✅ |
| SEC-3 | Run as an unprivileged user (`runtime_uid:runtime_gid`, default 1000:1000). Running as root is a per-template exception an admin must set explicitly. | ✅ |
| SEC-4 | Hard limits on every container: memory, memory + swap, CPU, PIDs (default 512), open files, log size. | ✅ |
| SEC-5 | Disk limits: the data directory is measured; starts and writes over the limit are refused, and servers that grow past it are stopped. Kernel-enforced quotas (XFS project quotas) are documented as the stronger option. | ✅ |
| SEC-6 | A dedicated bridge network with inter-container communication disabled. Containers reach the internet, not each other and not the panel's internal services. | ✅ |
| SEC-7 | Only the server's assigned allocations are published. No host networking, no host PID or IPC namespace. | ✅ |
| SEC-8 | The Docker socket is never mounted into a game container. The only mount is the server's own data directory (plus a size-limited tmpfs for `/tmp`). | ✅ |
| SEC-9 | Image allowlist: a server runs only its template's image or one from the template's `docker_images` list. Customers cannot enter an image name. | ✅ |
| SEC-9a | Read-only root filesystem where the template's image supports it. | ✅ |
| SEC-9b | Customers cannot change the startup command. Variables they edit are passed as environment values, never interpolated into a shell command by the panel. | ⬜ |

### 8.2 Files and backups

| ID | Requirement | Status |
|----|-------------|--------|
| SEC-10 | Path traversal protection: every file operation resolves relative to the server's data directory through a capability-based directory handle; `..`, absolute paths, and symlinks pointing outside are refused. | ✅ |
| SEC-11 | Symlinks created by the game while running cannot be used to escape (checked at use, not only at creation). | ✅ |
| SEC-12 | Archive extraction rejects entries that escape the destination (zip slip), absolute paths, device files, and links pointing outside; it enforces the disk limit while extracting (archive bombs). | ✅ |
| SEC-13 | Upload size limits and an editor size limit (4 MB). | ✅ |
| SEC-14 | Backups are stored outside the data directory, have a SHA-256 checksum verified before restore, and are downloadable only by the server's owner or permitted staff. | ✅ |
| SEC-15 | File and backup downloads are streamed with `Content-Disposition: attachment` and never rendered inline. | ⬜ |

### 8.3 Application

| ID | Requirement | Status |
|----|-------------|--------|
| SEC-20 | Admin-authored HTML is sanitised on the server before storage with an allowlist (basic formatting, links, images; `http`, `https`, `mailto` only; `rel="noopener noreferrer"`; no scripts, styles, or event handlers). | ✅ |
| SEC-21 | Every server route authorises with `ServerPolicy`; non-owners get 404, so UUIDs cannot be probed. | ✅ |
| SEC-22 | The admin area requires authentication and an access check on every route; after ADMIN-3, a permission check per route and per action. | ✅ / ⬜ |
| SEC-23 | All input is validated with typed request structs; authorisation is declared on the input. | ✅ |
| SEC-24 | CSRF protection on every state-changing request; session cookies `HttpOnly`, `SameSite`, and `Secure` in production. | ✅ (framework defaults; verify in the final audit) |
| SEC-25 | Passwords are hashed (bcrypt, 12 rounds). Never logged or serialised. | ✅ |
| SEC-26 | Rate limiting on auth routes, checkout, console commands, power actions, and file uploads. | 🚧 (checkout, console commands, and power actions are throttled) |
| SEC-27 | Uploaded branding and catalog images are validated as images, size-limited, and stored under generated names. | ✅ |
| SEC-28 | Prices are never taken from the client. Checkout re-quotes on the server. | ✅ (quote) / ⬜ (checkout) |
| SEC-29 | Money operations are atomic and safe under concurrency (R19). | ✅ |
| SEC-30 | Secrets (app key, mail credentials) live in the environment, not the database or the repository. Template variables that hold passwords are not shown to staff without the servers permission. | ✅ / ⬜ |
| SEC-31 | An audit log of admin actions (credit adjustments, suspensions, deletions, permission changes). The ledger already records the first. | ⬜ (see Q13) |
| SEC-32 | Console output and file names are rendered as text; ANSI is parsed to styled spans, never to HTML. | ✅ |
| SEC-33 | SQL only through the query builder or parameterised `db::query!`; sort and filter keys are allow-listed (TABLE AC). | ✅ / ⬜ |

### 8.4 Host

| ID | Requirement | Status |
|----|-------------|--------|
| SEC-40 | The panel process is the only Docker client. Document that access to the Docker socket equals root on the host, and how to run the panel with least privilege (rootless Docker or a socket proxy as options). | ✅ |
| SEC-41 | Document recommended host hardening: firewall limited to the allocation range and the panel port, separate disk or quota for server data, user namespace remapping. | ✅ |

---

## 9. Non-functional requirements

| ID | Requirement | Status |
|----|-------------|--------|
| NFR-1 | **Databases.** Every migration and query runs on SQLite and PostgreSQL. Schema builder and portable SQL only. CI runs the test suite on both. | ✅ |
| NFR-2 | **Deployment.** One binary plus built assets; SQLite needs no other service. Queue, cache, and sessions use the database by default. | ✅ |
| NFR-3 | **Tests.** HTTP feature tests for behaviour, direct tests for billing, jobs, listeners, and scheduled logic, subsystem fakes for mail and queue. No tests of the framework itself. Docker is faked behind a trait so runtime tests need no daemon. | ✅ / 🚧 (runtime) |
| NFR-4 | **Quality gates.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (both databases), `npm run types:check`, `npm run check`, `npm run build` all pass on `main`. | ✅ (CI) |
| NFR-5 | **Audits.** Periodic Opus audits for bugs, code quality, test quality, and features that look good but serve no purpose. Findings are fixed or recorded as open questions. | ⬜ (first audit after the product-config rework) |
| NFR-6 | **Visual checks.** Periodic Sonnet browser checks of look and feel (UI-5). | ⬜ |
| NFR-7 | **Billing correctness.** The billing run is idempotent, safe under overlap, and catches up after downtime with no drift. A run over 1,000 due servers finishes within one scheduler tick (60 s). | ✅ (correctness) / unmeasured (throughput) |
| NFR-8 | **Performance.** Pages render from bounded queries: paginated lists, no query per row. Console streaming uses server-sent events, one stream per open console. | 🚧 |
| NFR-9 | **Degradation without Docker.** With no Docker daemon (as on the demo host), the store, checkout, billing, dashboard, and admin all work. Server pages show "node offline" instead of failing; power, file, and backup actions answer 503; install jobs retry. No page returns 500 because Docker is missing. | 🚧 |
| NFR-10 | **Code.** Follows `AGENTS.md`: lean resource handlers, domain logic in `billing`/`store`/`runtime`, no speculative abstraction, comments only for a non-obvious why. | ✅ ongoing |
| NFR-11 | **Mail in development.** Mailpit on `127.0.0.1:1025` by default. | ✅ |
| NFR-12 | **Repository and demo.** Public GitHub repository `AVMG20/ctrlpanelnext`. Demo deployed to bitploy as a single app with SQLite on a persistent volume. | ✅ repo / ⬜ demo |
| NFR-13 | **Accessibility and devices.** Usable from 360 px wide, with keyboard, with visible focus (UI-7). | 🚧 |
| NFR-14 | **Time.** Billing times are stored to the whole second in UTC so they compare exactly on both databases; the UI shows local time. | ✅ |
| NFR-15 | **Licence.** MIT. No bundled third-party game artwork or logos. | ✅ |

---

## 10. Admin permissions matrix

Status: ⬜ planned. Today a single `users.is_admin` flag grants everything. This section is the target; the exact model is open (Q8).

**Roles**

- **Owner:** holds every permission implicitly. Cannot be removed or demoted while they are the last owner.
- **Staff:** holds any subset of the permissions below, assigned by an owner (or by staff holding `staff`).
- **Customer:** no admin access.

A user with at least one permission can enter `/admin` and sees the overview and only the navigation entries they may use.

**Permissions**

| Key | Name | Grants |
|-----|------|--------|
| `customers` | Customers and credits | View and edit customers; adjust credits; view their ledgers. |
| `catalog` | Catalog | Categories, products, options, addons. |
| `servers` | Servers | View all servers; open any server's manager; suspend, unsuspend, delete. |
| `infrastructure` | Game templates and allocations | Game template CRUD; allocation pool; node status. |
| `settings` | Settings and branding | Billing, branding, store content, network, and Docker settings. |
| `staff` | Staff users | Create, edit, and remove staff; assign permissions. |

**Matrix**

| Capability | Owner | `customers` | `catalog` | `servers` | `infrastructure` | `settings` | `staff` |
|------------|:-----:|:-----------:|:---------:|:---------:|:----------------:|:----------:|:-------:|
| Admin overview | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ | ✔ |
| List and view customers | ✔ | ✔ | | read-only owner name on servers | | | |
| Edit customer profile | ✔ | ✔ | | | | | |
| Adjust credits | ✔ | ✔ | | | | | |
| View a customer's ledger | ✔ | ✔ | | | | | |
| Categories, products, options, addons | ✔ | | ✔ | | | | |
| Preview hidden store pages | ✔ | | ✔ | | | | |
| List all servers | ✔ | read-only on the customer page | | ✔ | | | |
| Open any server's manager (console, files, …) | ✔ | | | ✔ | | | |
| Suspend / unsuspend / delete servers | ✔ | | | ✔ | | | |
| Game templates | ✔ | | | | ✔ | | |
| Allocations and node status | ✔ | | | | ✔ | | |
| Billing settings | ✔ | | | | | ✔ | |
| Branding and store content | ✔ | | | | | ✔ | |
| Network and Docker settings | ✔ | | | | | ✔ | |
| Manage staff and permissions | ✔ | | | | | | ✔ |
| Create or demote owners | ✔ | | | | | | |

**Rules**

- Permissions are checked on the server for every route and action; hiding navigation is not enforcement.
- `ServerPolicy` lets staff through only with `servers`; today it lets every admin through.
- Staff cannot grant a permission they do not hold, cannot edit their own permissions, and cannot edit an owner.
- Permission changes are recorded in the audit log (SEC-31).
- Staff are also customers of the store: they keep a balance and may own servers.

---

## 11. Roadmap and build process

Work is done by parallel agents on branches (worktrees) and merged to `main` by the lead. Each phase ends with all quality gates green (NFR-4).

| Phase | Work | Owner | Status |
|-------|------|-------|--------|
| 0 | Scaffold: Laravel for Rust starter, switch React → Vue 3 + shadcn-vue, domain foundation (models, migrations, settings, layouts), docs, PostgreSQL in CI. | Opus | ✅ |
| 1a | Billing engine: ledger, pricing, prepaid hourly engine, billing run, billing page with cancellation, notifications inbox, admin users + credits + billing settings. | Wave 1 agent | ✅ merged (`c43384f`) |
| 1b | Catalog admin and storefront: categories, products, options, addons, branding, store content, rich text, server-quoted configurator, demo artwork. | Wave 1 agent | ✅ merged (`bb5ddfc`) |
| 1c | Secure Docker runtime: hardened containers, lifecycle jobs, console stream, files, backups, allocations, disk limits, game template and allocation admin, `docs/security.md`. | Wave 1 agent | ✅ merged (with checkout and the billing ↔ runtime listeners from 4a) |
| 2 | Product-config rework: install-time-only options, toggle display, per-product addon display, no RAM/disk upsells, seed cleanup (STORE-8, -9, -13, -14; SEED-4, -5). | Agent | 🚧 |
| 3 | Audit 1: bugs, code quality, test quality, purposeless features. | Opus | ⬜ |
| 4a | Checkout, customer dashboard, account settings, billing ↔ runtime event wiring (CHK, DASH, BILL-14, NOTIF-9 to -11). | Wave 2 agent | ⬜ |
| 4b | Server manager UI (all tabs) and admin servers (SRV, ADMIN-42, -43). | Wave 2 agent | ⬜ |
| 4c | Permissions and the Users / Customers split (ADMIN-2, -3, -20, -21; section 10). | Wave 2 agent | ⬜ |
| 5 | Data tables across the admin area (TABLE), then a Sonnet visual check. | Data tables agent, Sonnet | ⬜ |
| 6 | Design polish, one pass per page; checkout first (UI-4). | Agents | ⬜ |
| 7 | Final audit, including the security requirements in section 8. | Opus | ⬜ |
| 8 | Demo deploy to bitploy: single app, SQLite on a volume, runtime in degraded mode (NFR-9, NFR-12). | Lead | ⬜ |

**Dependencies**

- 4a needs 1c merged (install job, allocations) and 2 merged (final option model).
- 4b needs 1c merged.
- 4c touches every admin route; merge it before 5 so the tables agent builds on the final navigation and authorisation.
- 8 needs NFR-9 verified on a host with no Docker.

**Later (not scheduled):** payment gateways, remote node daemon, and the other items in section 12.

---

## 12. Out of scope

Not part of this version. Listed so nobody builds them by accident.

| Item | Note |
|------|------|
| Payment gateways (Stripe, PayPal, …), invoices, taxes, fiat pricing | Credits only. `billing::add_credits` is the future entry point. |
| Remote nodes / a node daemon (a "Wings") | Servers run on the panel host. The runtime sits behind a trait so a remote implementation can follow. |
| Billing periods other than hourly prepaid on monthly prices | Deliberately removed compared with the old CtrlPanel. |
| RAM, CPU, or disk upsells; in-place plan upgrades and downgrades | A customer who needs more buys a bigger plan (see Q6). |
| Options that can be changed in-game or in the panel (difficulty, game mode, …) | STORE-13. |
| Pterodactyl integration or import of Pterodactyl eggs, and migration from old CtrlPanel | The template format is its own. |
| Public REST API and API keys | Only `/api/version` exists. |
| Sub-users (sharing a server with other accounts) | |
| Server schedules (cron-style tasks), SFTP access, per-server databases | `database_limit` exists in `Limits` but is unused. |
| Vouchers, coupons, referrals, partner discounts, credit earning | Features of the old CtrlPanel; not carried over yet. |
| Tickets / support desk | |
| Translations | English only. |
| Deep theming (custom colours, CSS editor, page builder) | Five presets; operators who want more fork the project. |
| Official game logos or artwork | Original generated art only. |
| Two-factor authentication, social login | See Q15. |
| Plugin or extension system | |

---

## 13. Open questions

For the product owner unless marked (eng). Each answer becomes a requirement or an out-of-scope line.

| # | Question | Why it matters |
|---|----------|----------------|
| Q1 | Is email verification required, and for what (ordering, or nothing)? | `email_verified_at` exists; there are no verification routes. Affects checkout. |
| Q2 | How do customers get credits before gateways exist? Admin grants only, a signup bonus, something else? | Without an answer a new customer cannot buy anything on a real install (DASH-9). |
| Q3 | On cancellation, is the server's data deleted immediately or kept for a period? Same question for termination. | The events say "remove container and data"; customers may expect a window to download a backup. |
| Q4 | Is "cancel" the only way for a customer to end a server, or is there a separate "delete"? Can a cancelled server be reactivated? | Defines the settings tab and the `cancelled` → `deleting` flow. |
| Q5 | Stock: decrement at checkout, and restore when a server is cancelled or terminated? | `products.stock` exists; only the display and the order check use it. |
| Q6 | Is there any upgrade path between plans, or is it always "buy a new server and move the files"? | With no RAM/disk upsells, growing customers need an answer. |
| Q7 | Are servers billed while `installing` and `install_failed`? Today both are billable. Should a failed install stop billing or refund? | Customers would pay for a server that never worked. |
| Q8 | Permission model: the six fixed permissions in section 10, or named roles an owner can define? Any read-only variants? | Decides the schema for wave 2 (4c). |
| Q9 | (eng) Remove `memory_mb`, `disk_mb`, `cpu_percent` from `AddonResource`, or keep them in the engine and hide them in the admin UI? | "No RAM/disk upsells" could be a product default or a hard rule. Forkers may want them. |
| Q10 | May customers change install-time options later (Minecraft version, server software) from the startup tab? If the option value had a surcharge, does the price change? | SRV-51 and the price snapshot (I3) interact. |
| Q11 | Do admin-suspended servers stay forever, or is there a retention limit? | Billing never terminates them (R14); their data keeps using disk. |
| Q12 | Should checkout be blocked when the node is offline? On the demo (no Docker) an order would leave a server `installing` and billed. | NFR-9 and Q7 together. Options: block orders, allow and never bill until installed, or demo mode. |
| Q13 | Is an audit log of admin actions required for this version? | SEC-31; needed once several staff exist. |
| Q14 | Can customers be deleted or disabled? What happens to their servers and ledger? | The ledger is append-only; deleting a user conflicts with it. |
| Q15 | Is two-factor authentication required for staff? | Staff can reach every customer's files and console. |
| Q16 | Can a negative balance (after an admin adjustment) do anything beyond suspending servers at the next hour? Should purchases be blocked explicitly? | `can_afford` already fails; confirm that is all that is wanted. |
| Q17 | Credit display: trim all trailing zeros (`8`, `12.5`) or keep a minimum of two decimals (`8.00`, `12.50`)? | BILL-15; tiny hourly amounts need three decimals either way. |
| Q18 | Do backups count against the server's disk limit, or have their own size cap? | Backups live outside the data directory; without a cap, slots × disk size bounds host usage. |
| Q19 | Limits per customer: maximum servers, maximum orders per hour? | Abuse control on a credits-only store. |
| Q20 | Notification preferences: can customers turn off emails per type? Is the 24-hour termination warning lead time configurable? | The lead time is a constant today. |
| Q21 | Demo on bitploy: public demo logins, a periodic reset, restricted admin actions? | Anyone with the admin demo login could change branding or delete the catalog. |
| Q22 | Minecraft EULA: is the notice in the product text enough, or must checkout have an explicit checkbox (CHK-10)? | The template sets `EULA=TRUE` on the customer's behalf. |
| Q23 | (eng) Should priced option values exist at all once options are install-time only? | Keeps or removes `product_option_values.price_per_month` and the quote lines for options. |
| Q24 | Is a per-server database feature planned? If not, remove `database_limit`. | Unused column on two tables. |

## 14. Decisions

The product owner delegated these calls to the engineering lead (2026-12-09). Each answers the open question with the same number; requirements above that conflict with a decision follow the decision.

| # | Decision |
|---|---|
| D1 | Email verification is an admin setting (`require_verified_email`, default off). When on, checkout requires a verified email. |
| D2 | Credits come from admin grants and an optional signup bonus (`Billing::signup_bonus`, default 0, demo seed sets one). Granted through `billing::add_credits`. |
| D3 | Cancelling or termination ends the server: the container is removed and its data and backups are deleted by a queued job. Customers are told to download a backup first. No retention window in this version. |
| D4 | "Cancel" is the only way a customer ends a server (it is the delete). A cancelled or terminated server cannot be reactivated; they buy a new one. |
| D5 | Stock decrements at checkout and is restored when a server is cancelled or terminated. |
| D6 | Plan changes (upgrade/downgrade within a category, pro-rated) are planned for a later version; out of scope now. |
| D7 | `installing` is billed. `install_failed` is not: billing pauses and the unused prepaid time is refunded; a successful reinstall resumes billing. |
| D8 | Six fixed permissions plus an owner flag (section 10). No owner-defined roles and no read-only variants in this version. |
| D9 | `memory_mb`, `disk_mb` and `cpu_percent` are removed from `AddonResource` entirely. Specs come from packages. Forkers can add them back. |
| D10 | Customers may change an install-time option later from the startup tab only when every value of that option has the same price; changing it reinstalls with confirmation. Priced options are fixed at purchase. |
| D11 | Admin-suspended servers stay until an admin unsuspends or deletes them. No automatic retention limit. |
| D12 | Checkout is blocked with a clear message when the node is offline (Docker unreachable) or there are not enough free allocations. |
| D13 | A minimal activity log ships in this version: server actions (power, files, backups, startup, settings) visible to the owner and staff, and staff actions in the admin area. |
| D14 | Customers can be disabled, not deleted. Disabling logs them out, blocks login, and admin-suspends their servers. The ledger is untouched. |
| D15 | Two-factor authentication is planned for a later version. |
| D16 | `can_afford` failing is enough; negative balances need no extra rule. |
| D17 | Trim all trailing zeros (`8`, `12.5`, `0.055`). |
| D18 | Backups count against backup slots only. Each backup is capped at the server's disk limit. |
| D19 | `Billing::max_servers_per_customer` (default 10, 0 = unlimited) is enforced at checkout. Checkout is rate limited. |
| D20 | No per-type notification preferences in this version. The 24-hour termination warning lead stays a constant. |
| D21 | Demo mode (`APP_DEMO=true`): the login page shows the demo logins, destructive admin settings (branding uploads, staff, deleting catalog items) are read-only, and the seed can be re-run nightly. |
| D22 | Game templates get a `eula_url` field. When set, checkout shows a required "I accept the EULA" checkbox linking to it. |
| D23 | Priced option values stay (a premium modpack can cost more). |
| D24 | `database_limit` is removed from products and servers; there is no database feature. |
