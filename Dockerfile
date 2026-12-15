# syntax=docker/dockerfile:1
# A2APeer: one image serving the REST API, the MCP endpoint and the dashboard.

# ---- dashboard ---------------------------------------------------------------
FROM node:24-alpine AS web
WORKDIR /web
RUN npm install -g pnpm@9
COPY frontend/package.json frontend/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend/ ./
RUN pnpm build

# ---- backend -----------------------------------------------------------------
FROM rust:1-slim-bookworm AS api
WORKDIR /src
# Build dependencies first so source edits do not invalidate the cache.
COPY backend/Cargo.toml backend/Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && touch src/lib.rs \
    && cargo build --release \
    && rm -rf src
COPY backend/ ./
RUN touch src/main.rs src/lib.rs && cargo build --release

# ---- runtime -----------------------------------------------------------------
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app a2apeer \
    && mkdir -p /data && chown a2apeer /data
WORKDIR /app
COPY --from=api /src/target/release/a2apeer /app/a2apeer
COPY --from=web /web/dist /app/web
ENV A2A_BIND=0.0.0.0:8080 \
    A2A_STATIC_DIR=/app/web \
    A2A_DATA_DIR=/data \
    RUST_LOG=a2apeer=info,tower_http=info
USER a2apeer
VOLUME ["/data"]
EXPOSE 8080
CMD ["/app/a2apeer"]
