# The tag pins the same Rust as rust-toolchain.toml, which isn't copied so rustup doesn't fetch its extra components.
FROM rust:1.100.1-slim-trixie AS build

WORKDIR /app

# Dependencies compile in their own layer, so source edits don't rebuild them. The stub crate
# roots name the dependencies Cargo would otherwise warn about as unused.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo 'use mimalloc as _; fn main() {}' > src/main.rs \
    && echo 'use csv as _; use laravel as _;' > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM node:24-bookworm-slim AS assets

WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY vite.config.js ./
COPY resources resources
COPY public public
# Tailwind scans the handlers for classes (see resources/css/app.css).
COPY src/http src/http
RUN npm run build

FROM debian:trixie-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends libcap2-bin \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home-dir /app app

WORKDIR /app

COPY --from=build /app/target/release/seasonal-gear ./seasonal-gear
COPY public public
COPY --from=assets /app/public/build public/build
COPY resources/views resources/views
COPY resources/data resources/data

# Vercel routes to port 80, which a non-root process may only bind with this capability.
RUN setcap CAP_NET_BIND_SERVICE=+eip seasonal-gear \
    && mkdir -p storage \
    && chown app:app storage

# Laravel Rust only reads PORT on Laravel Cloud, and binds to localhost unless told otherwise.
ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=80

USER app

CMD ["./seasonal-gear", "serve"]
