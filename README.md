# CtrlPanel Next

The next version of [ctrlpanel.gg](https://ctrlpanel.gg): a credit-based game server store, a billing system with hourly pro-rated charges, and its own game server panel. The panel runs game servers as Docker containers on the same host it is installed on, from data-driven game templates (like Pterodactyl eggs).

Built with [Laravel for Rust](https://laravel.com/rust/docs), Inertia, Vue 3, Tailwind CSS, and shadcn-vue. It ships as a single binary.

## Running locally

Requirements: a recent stable Rust toolchain and Node.js 22+. Docker is needed for running game servers.

```sh
cp .env.example .env          # then set APP_KEY, e.g. with `cargo run -- key:generate`
npm install
cargo run -- migrate
cargo run -- db:seed          # demo store: 5 games, 15 plans, addons, users
npm run dev                   # app server, queue worker, and Vite
```

Log in as `admin@example.com` or `demo@example.com` with the password `password`.

Mail goes to [Mailpit](https://mailpit.axllent.org) on `127.0.0.1:1025` by default (web UI on port 8025). Set `MAIL_MAILER=log` to write mail to the log instead.

## SQLite or PostgreSQL

SQLite is the default, so the whole app is one binary plus one database file:

```ini
DB_CONNECTION=sqlite
DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&busy_timeout=5000
```

To use PostgreSQL instead:

```ini
DB_CONNECTION=postgres
DATABASE_URL=postgres://postgres@127.0.0.1/ctrlpanel
```

Every migration and query is portable between the two.

## Checks

```sh
cargo fmt
cargo clippy --all-targets
cargo test                    # SQLite, no services needed
TEST_DATABASE_URL=postgres://postgres@127.0.0.1/ctrlpanel_test cargo test
npm run types:check
npm run check
npm run build
```

See `AGENTS.md` for the project layout and domain rules.

## License

MIT, see `LICENSE.md`.
