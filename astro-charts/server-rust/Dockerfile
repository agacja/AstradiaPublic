# Build context: astro-charts. No Node or Go runtime is included.
FROM node:22-bookworm-slim AS frontend
WORKDIR /build
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY src ./src
COPY public ./public
# The backtest page reads src/data/public-curves (monthly, rounded). The daily
# research curves under scripts/data are deliberately not in this build context.
COPY index.html vite.config.ts tsconfig.json tsconfig.app.json tsconfig.node.json ./
# The id of your own Privy app: docker build --build-arg VITE_PRIVY_APP_ID=...
ARG VITE_PRIVY_APP_ID
ARG VITE_AUTH_PROVIDER=privy
ENV VITE_PRIVY_APP_ID=$VITE_PRIVY_APP_ID VITE_AUTH_PROVIDER=$VITE_AUTH_PROVIDER
RUN npx tsc -p tsconfig.app.json --tsBuildInfoFile /tmp/frontend.tsbuildinfo && npx vite build

FROM rust:1.94-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev libclang-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY server-rust/Cargo.toml server-rust/Cargo.lock ./server-rust/
COPY server-rust/src ./server-rust/src
COPY server-rust/data ./server-rust/data
COPY ephemeris-service ./ephemeris-service
RUN cargo build --release --locked --manifest-path server-rust/Cargo.toml --bin api
RUN cargo build --release --locked --manifest-path ephemeris-service/Cargo.toml

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 && rm -rf /var/lib/apt/lists/* && groupadd --system astradia && useradd --system --gid astradia astradia
WORKDIR /app
COPY --from=build /build/server-rust/target/release/api /app/api
COPY --from=build /build/ephemeris-service/target/release/astradia-ephemeris /app/ephemeris
COPY --from=build /build/ephemeris-service/data/ephemeris /app/ephemeris-data
COPY --from=frontend /build/dist /app/dist
ENV EPHEMERIS_BINARY=/app/ephemeris ASTRADIA_EPHEMERIS_PATH=/app/ephemeris-data FRONTEND_DIST=/app/dist
USER astradia
EXPOSE 8080
CMD ["/app/api"]
