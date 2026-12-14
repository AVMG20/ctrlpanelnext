# The public demo image: one container running the web server, a queue worker and the scheduler,
# with the database and server files in /data. Real installs run game servers through the host's
# Docker Engine instead; this image sets APP_DEMO=true, which simulates it.

FROM node:24-trixie-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY vite.config.ts tsconfig.json components.json ./
COPY resources ./resources
COPY public ./public
RUN npm run build

FROM rust:1.100-slim-trixie AS binary
WORKDIR /app
ENV CARGO_BUILD_BUILD_DIR=/app/target CARGO_INCREMENTAL=0
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY database ./database
COPY templates ./templates
RUN cargo build --release --locked && strip target/release/ctrlpanelnext

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 1000 app \
    && mkdir -p /data && chown app:app /data
WORKDIR /app
COPY --from=binary /app/target/release/ctrlpanelnext ./ctrlpanel
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY docker/entrypoint.sh ./entrypoint.sh
RUN ln -s /data/storage /app/storage && chown -R app:app /app

ENV APP_ENV=production \
    APP_DEBUG=false \
    APP_DEMO=true \
    SERVER_HOST=0.0.0.0 \
    LOG_CHANNEL=stderr \
    DB_CONNECTION=sqlite \
    DATABASE_URL="sqlite:///data/database.sqlite?mode=rwc&journal_mode=wal&busy_timeout=5000" \
    QUEUE_CONNECTION=database \
    CACHE_STORE=database \
    SESSION_DRIVER=database \
    MAIL_MAILER=log

# mimalloc otherwise commits its arenas up front and holds freed pages, about 12 MB per idle process.
ENV MIMALLOC_ARENA_EAGER_COMMIT=0 \
    MIMALLOC_PURGE_DELAY=0

USER app
EXPOSE 8000
ENTRYPOINT ["tini", "--", "sh", "/app/entrypoint.sh"]
