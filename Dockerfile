FROM node:26-slim AS assets
WORKDIR /app
RUN npm install --global corepack && corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/website/package.json apps/website/
COPY packages/api-client/package.json packages/api-client/
RUN pnpm install --frozen-lockfile --filter padb
COPY resources resources
COPY vite.config.ts tsconfig.json ./
# See ADR 0011.
ARG COMMIT_SHA=""
RUN export VITE_COMMIT_SHA="$COMMIT_SHA" && pnpm exec vp build && pnpm exec vp build --ssr

FROM rust:1.100-slim-trixie AS server
WORKDIR /app
ENV CARGO_NET_GIT_FETCH_WITH_CLI=true
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY apps/api/Cargo.toml apps/api/Cargo.toml
COPY apps/api/src apps/api/src
COPY src src
COPY database database
RUN cargo build --release --locked -p padb

FROM node:26-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
RUN mkdir -p storage && chown node:node storage
COPY --from=server /app/target/release/padb /usr/local/bin/padb
COPY --from=assets /app/public public
COPY --from=assets /app/bootstrap/ssr bootstrap/ssr
COPY resources/views resources/views
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0 SERVER_PORT=8000 INERTIA_SSR=true
USER node
EXPOSE 8000
# See ADR 0017.
CMD ["sh", "-c", "padb migrate:isolated && exec padb serve"]
