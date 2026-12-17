# Astradia Public

**The public source of [Astradia](https://astradia.xyz).**

Astradia brings together personal astrology, social discovery, market research
and trading tools. This repository holds the source of the application: the
web client, the Rust API, the Go social service and the astronomy service.
**The proprietary signal engine and the trading bot are maintained separately
and are not included here.** Where the application needs them, this source has
a stub that says so.

[What is and is not here](docs/PUBLIC-BOUNDARY.md) · [Architecture](docs/ARCHITECTURE.md) · [Security model](docs/SECURITY-MODEL.md) · [Execution safety](docs/EXECUTION-SAFETY.md)

## What is here

| Folder | What it is |
| --- | --- |
| `astro-charts/src` | The web client: React, TypeScript and Vite. Every page of the product, the copy it shows, and the client for the API |
| `astro-charts/server-rust` | The API: Rust, Axum, PostgreSQL and Redis. Accounts and sign-in, memberships and payments, natal charts and the personal readings, sky facts, the wallet and manual trading screens, audio briefings, the public asset pages |
| `astro-charts/server-go` | The social service: Go and PostgreSQL. Profiles, friendships, consent, the wall, comparisons between friends |
| `astro-charts/ephemeris-service` | The astronomy service: Rust over the Swiss Ephemeris, under its own AGPL license |
| `astro-charts/scripts` | Tests of the web client and a few maintenance scripts |
| `docs` | The publication boundary, and the architecture, security and execution-safety documents |

## What is not here

- **How a market signal is worked out.** The scoring, the weights, the
  thresholds, the calibration, the asset tables, and every market model built
  on them, in any language.
- **The trading bot.** How a strategy decides, how a position is sized, how
  orders are planned, sent and followed, and how the product recognizes its own
  orders.
- **What would give either away.** Tests and fixtures that pin the output of
  the engine or the bot, research and backtest material, the exact hour of an
  asset's chart, and audits.
- **Production.** Deployment descriptors, environment files, backups,
  credentials and account data.

A withheld part is not silently missing. The file is still there with the
types the rest of the code uses and a notice that begins
`WITHHELD FROM THE PUBLIC SOURCE`. A route whose handler is withheld answers
`501` with the same notice, and a browser-side indicator answers with an empty,
neutral result. So everything here compiles, and its tests pass, without the
engine. [The boundary document](docs/PUBLIC-BOUNDARY.md) has the whole list.

```mermaid
flowchart TB
    UI["Web client: React and TypeScript"] --> API["Rust API: identity, membership, readings, sky facts"]
    API -. "stubbed here" .-> ENGINE["Signal engine: withheld"]
    WORKER["Trading bot worker: withheld"] -.-> API
    API --> EPH["Astronomy service: Swiss Ephemeris, AGPL"]
    API --> SOCIAL["Go social service"]
    API --> DB[(PostgreSQL)]
    SOCIAL --> DB
    API --> STATE[(Redis)]
```

## Run the web client

Node 22 or newer. Mock mode runs the client alone, on made-up data, with no
server, account or wallet:

```sh
cd astro-charts
npm ci
npm run dev:mock
```

Open the local address Vite prints. The data behind every page in this mode is
invented in `src/mocks`; none of it is a reading of the real models.

## Build and test

Rust 1.94.1, Go 1.26 and Node 22. `.github/workflows/checks.yml` is the exact
list of commands; the short form, from `astro-charts`:

```sh
npm ci --ignore-scripts
npm run build:frontend                                   # type-check and bundle the client
cargo build --locked --manifest-path ephemeris-service/Cargo.toml
cargo test --locked --manifest-path server-rust/Cargo.toml
(cd server-go && GOWORK=off go test -race ./...)
```

The API and social-service tests need a disposable PostgreSQL and the
astronomy service on loopback. [`astro-charts/server-rust/README.md`](astro-charts/server-rust/README.md)
says how to start both. Never point the tests at a database you care about.

## What CI enforces

| Area | Enforced on every push |
| --- | --- |
| Publication | Every file is listed with its hash in a reviewed manifest; private paths, missing withheld notices, unexpected binary files and common secret formats fail; the full history is scanned for secrets |
| Rust API and astronomy service | `cargo fmt`, the tests against PostgreSQL and the astronomy service, and clippy with warnings as errors. `unsafe` is denied in the API outside one FFI module and forbidden in the astronomy service; outside tests the API has no `unwrap`, and no `expect` without a written reason |
| Web client | The tests in `astro-charts/scripts`, the strict type-check and the production build, with the build guard that keeps server code out of the bundle |
| Go social service | `gofmt`, `go vet`, and the tests under the race detector against a disposable PostgreSQL |
| Dependencies | When a lock file or a policy changes: cargo-audit and cargo-deny for both Rust crates, govulncheck for the Go module |

Every GitHub Action in the workflows is pinned to a commit.

## Publication boundary

This repository has its own Git history. It is not a fork or a mirror of the
private application: an export copies reviewed paths into fresh files, replaces
the withheld parts with stubs, and nothing of the private history comes along.

`python3 scripts/check-public-boundary.py` checks every tracked file against
the reviewed manifest (`public-files.json`), rejects unapproved files and
imports, and detects common secret formats. CI repeats it and runs a dedicated
Gitleaks scan. Install the local pre-push check with:

```sh
git config core.hooksPath .githooks
```

These checks support review; they are not a guarantee against a bad publication
decision. **Do not merge, mirror-push, or copy whole directories from the
private repository.** Follow [the publication procedure](docs/PUBLIC-BOUNDARY.md)
for updates.

## Rights and contributions

This is a public, source-visible repository. No repository-wide open-source
license is granted for Astradia-authored material; see
[COPYRIGHT.md](COPYRIGHT.md). The astronomy service retains its AGPL license,
its protocol file retains its MIT license, and third-party notices remain in
their component directories.

Issues and focused pull requests about the published code are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) before proposing changes. Do not attach
private engine code, customer information, access tokens, or account exports.

Nothing here is trading advice or evidence of investment performance. The
backtest curves the client can draw (`astro-charts/src/data/public-curves`) are
the reduced monthly form the website itself shows, and the mock data is
invented.
