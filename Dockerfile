# syntax=docker/dockerfile:1

FROM node:24-bookworm-slim AS frontend
WORKDIR /app/web
ENV CI=true
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build:export

FROM rust:1-bookworm AS rust-build
WORKDIR /app/backend
COPY backend/Cargo.toml backend/Cargo.lock* ./
COPY backend/assets ./assets
COPY backend/src ./src
RUN cargo build --release

FROM debian:bookworm-slim AS runtime
ARG APP_VERSION=development
LABEL org.opencontainers.image.title="Kinsena" \
      org.opencontainers.image.version=$APP_VERSION \
      org.opencontainers.image.source="https://github.com/raquezha/kinsena"
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -u 1000 node
WORKDIR /app
ENV HOST=0.0.0.0 \
    PORT=8080 \
    STATIC_DIR=/app/static \
    DB_PATH=/app/data/kinsena.db
COPY --from=rust-build --chown=node:node /app/backend/target/release/kinsena-server ./kinsena-server
COPY --from=frontend --chown=node:node /app/web/out ./static
RUN mkdir -p /app/data && chown node:node /app/data
USER node
EXPOSE 8080
VOLUME /app/data
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080 && printf 'GET /api/v1/health HTTP/1.0\\r\\nHost: 127.0.0.1\\r\\n\\r\\n' >&3 && grep -q '200 OK' <&3"]
CMD ["/app/kinsena-server"]
