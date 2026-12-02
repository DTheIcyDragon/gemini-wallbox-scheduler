# Stage 1: Vue 3 Frontend bauen
FROM node:22-alpine AS frontend-builder
WORKDIR /app/frontend

COPY frontend/package*.json ./
RUN npm ci

COPY frontend/ ./
RUN npm run build

# Stage 2: Rust Backend bauen
FROM rust:1-bookworm AS backend-builder
WORKDIR /app/backend

# Abhängigkeiten vorab cachen
COPY backend/Cargo.toml backend/Cargo.lock* ./
RUN mkdir -p src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Echten Quellcode & Migrationen bauen
COPY backend/ ./
RUN touch src/lib.rs src/main.rs && cargo build --release

# Stage 3: Schlankes Runtime-Image
FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates tzdata curl && \
    rm -rf /var/lib/apt/lists/*

COPY --from=backend-builder /app/backend/target/release/wallbox-backend /app/wallbox-app
COPY --from=frontend-builder /app/frontend/dist /app/static

RUN mkdir -p /data

ENV PORT=8080 \
    DATA_DIR=/data \
    STATIC_DIR=/app/static \
    RUST_LOG=wallbox_backend=info,tower_http=info

EXPOSE 8080
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1

CMD ["/app/wallbox-app"]
