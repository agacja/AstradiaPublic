# server-rust: the Astradia API

The Rust service behind astradia.xyz. It serves the React build and the
`/api` routes: accounts and sign-in, memberships and payments, natal charts
and the personal readings, the sky facts, the wallet and manual trading
screens, the audio briefings, the Arcana game and the public asset pages. The
social service (`../server-go`) is reached through it, and the astronomy
comes from `../ephemeris-service`, which runs as a separate process.

## What is not here

This is the public source. Astradia's signal engine, the strategies that turn
its readings into decisions, and the trading worker that acts on them are not
published. `src/withheld.rs` says how that looks in the code:

- A withheld module is still present with the types and function signatures
  the rest of the service uses, so the crate compiles and can be read in
  place. Its functions answer with the "not included in the public source"
  error.
- A route whose handler is withheld is still routed when the web app calls
  it, and answers `501` with the same notice.
- The engine's tables, the hours and places of the asset births, the
  reference fixtures and the worker's programs (`bot`, `replay`, `preflight`,
  `benchmark`) are left out.

Nothing in this crate computes a trading signal, and it cannot place an order:
the half of the exchange client that sends orders is withheld with the worker.
`docs/PUBLIC-BOUNDARY.md` at the top of the repository has the whole list.

## Build and test

Rust 1.94 and Node 22. From `astro-charts`:

```sh
npm ci
npm run build:frontend
cargo build --locked --manifest-path ephemeris-service/Cargo.toml
cargo build --locked --manifest-path server-rust/Cargo.toml --bins
cargo fmt --check --manifest-path server-rust/Cargo.toml
cargo clippy --locked --manifest-path server-rust/Cargo.toml --all-targets -- -D warnings
```

The tests need two local services:

- PostgreSQL on a loopback address and a port other than 5432, with
  `schema/legacy.sql` loaded, named by `PLATFORM_TEST_DATABASE_URL`. The tests
  use temporary schemas and dummy users. Never point them at a database you
  care about.
- The astronomy service, started with a dummy `EPHEMERIS_SERVICE_SECRET` of 32
  or more characters and `EPHEMERIS_BIND=127.0.0.1:8091`. The tests read
  `EPHEMERIS_SERVICE_URL=http://127.0.0.1:8091`, the same secret, and
  `EPHEMERIS_ALLOW_LOOPBACK=true`.

```sh
cargo test --locked --manifest-path server-rust/Cargo.toml
```

`.github/workflows/checks.yml` at the top of the repository runs exactly this.

## Running it

`.env.example` lists what the API reads at start. It needs PostgreSQL with the
schema loaded, Redis and the astronomy service; it refuses to start without
its three secrets. `npm run dev:server` starts it on port 8090, where the Vite
dev server (`npm run dev`) expects it.

Without the withheld parts the pages that show a signal, a score or a forecast
say that the reading is unavailable. `npm run dev:mock` runs the web app alone
against made-up data, with no API at all.

## Layout

| path | what it holds |
|---|---|
| `src/runtime.rs`, `src/bin/api.rs` | the start of the service |
| `src/security.rs`, `src/vault.rs` | sessions, request limits, the sealed store of members' trading keys |
| `src/ephemeris.rs`, `src/transits.rs` | the client of the astronomy service and the chart of a moment |
| `src/exchange.rs`, `src/closes.rs`, `src/signing.rs` | market data and balances read from the exchange, and request signing |
| `src/state.rs` | what Redis holds |
| `src/display/` | sky facts, the astro map and the life themes of a chart |
| `src/platform/` | every route of the product, one module per feature |
| `src/engine.rs`, `src/strategy.rs`, `src/model.rs`, `src/platform/{signals,forecasts,comparison,financial,analysis}.rs` | withheld: signatures only |
| `data/` | the texts and tables of the published features |
| `schema/legacy.sql` | the base tables, for an empty database and for the tests |
