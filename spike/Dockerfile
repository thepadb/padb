# PROTOTYPE: one image, run as two services (the app, and the Inertia SSR server).
FROM node:22-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build:ssr

FROM rust:1.99-slim-bookworm AS server
WORKDIR /app
COPY . .
RUN cargo build --release --locked && cp target/release/spike /spike

FROM node:22-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=server /spike /usr/local/bin/spike
COPY --from=assets /app/public public
COPY --from=assets /app/bootstrap/ssr bootstrap/ssr
COPY resources/views resources/views
COPY storage storage
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0 SERVER_PORT=8000 INERTIA_SSR=true
EXPOSE 8000
CMD ["sh", "-c", "spike migrate:isolated && exec spike"]
