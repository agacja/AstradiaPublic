# Public/private publication boundary

The public repository is a curated copy of the application's source, not a
filtered view of private Git history. Since December 2026 it holds the whole
application, in the private repository's own folder layout, with the signal
engine and the trading bot taken out. A file being frontend code does not
automatically make it suitable for publication: client helpers can contain
business rules, and fixtures can reveal model behavior even when the
implementation itself is absent.

## Published

- The web client: pages, components, copy and interpretation texts, types, the
  API client, and display code that maps a value the server sends to what a
  page shows.
- The Rust API: accounts, sign-in and sessions, rate limiting, memberships and
  payment-notification verification, natal charts, the personal readings, sky
  facts, custom coins, the wallet and manual trading routes, audio briefings,
  operator controls and the emergency stop, and the state, lease, nonce,
  signing and credential-envelope modules under them.
- Exchange reads: prices, candles, balances and positions.
- The Go social service: profiles, friendships, consent, the wall, comparisons
  between friends, and its schema migrations.
- The astronomy service, with its existing licenses and notices.
- The list of assets with the day and the place of each chart.
- Backtest curves in the reduced form the website shows: one rounded point a
  month.
- Mock-mode data that is invented, and tests that use synthetic data.
- Dockerfiles of the API and the astronomy service, example environment files
  with placeholders only, and the dependency policies.

## Withheld

- Scoring equations, feature transformations and weighted aggregations.
- Parameter tables, calibration coefficients, asset-specific interpretations,
  action thresholds, risk and sizing policies, and strategy selection
  internals.
- Current or historical implementations of these systems in any language.
- Market models presented as display code: anything that turns the sky into a
  market judgment (bullish, bearish, volatile, hold, wait, a score), on the
  server or in the browser, with the numbers it reads.
- The trading worker, order planning, the half of the exchange client that
  sends orders, execution journals and replay engines.
- Anything that would help an outsider tell the product's exchange activity
  apart from anyone else's.
- The hour of an asset's chart, and the coordinates and weights the engine
  keeps with it.
- Model parity fixtures, calibration datasets, research material, audits,
  detailed backtest exports and precomputed trading outputs, and tests that pin
  what the engine or the bot answers.
- Mock data that rebuilds a reading the way the server does, and snapshots of
  real model replies.
- Production configuration, deployment descriptors, private environment files,
  user and payment records, logs, backups, database exports, credentials,
  production identifiers and private compiled artifacts.

## How a withheld part looks in the source

- A withheld module that other code depends on is published as a stub: the
  types and signatures the rest of the source uses, and a notice that begins
  `WITHHELD FROM THE PUBLIC SOURCE`. `astro-charts/server-rust/src/withheld.rs`
  holds the one error and the one HTTP reply every stub gives.
- A route whose handler is withheld stays routed when the web client calls it,
  and answers `501`.
- A browser-side indicator answers with an empty, neutral result, so the page
  that shows it still builds.
- A file that is published with one part removed carries the same notice where
  the part was.
- Everything else that is withheld is simply absent.

`scripts/check-public-boundary.py` knows the files that exist only in such a
form and fails when one of them has lost its notice.

## What changed from the earlier edition

Until December 2026 this repository held extracts: a reviewer interface, a
platform-core crate, two Go packages and the astronomy service. Request
authentication, rate limiting and the exchange adapter were described and not
published. The owner then chose to publish the application itself. Sign-in,
sessions, rate limiting, operator controls, exchange reads and the manual
trading routes are now here. The engine, the strategies and the worker are
not, and neither is the code that sends an order.

## Update procedure

1. Work in this repository's independent checkout. Do not add a private repo as
   an upstream and do not merge its history.
2. Produce the update with the export kept in the private repository, not by
   copying folders. The export fails closed: every private file must match a
   rule that publishes it, withholds it or replaces it with a public form; a
   new file that matches none stops the export. A replaced file is derived by
   edits that name the text they expect, so a private file that changed stops
   the export instead of being published as it is.
3. Review each newly published file and its complete import closure. Check
   comments, examples, generated files, logs and test fixtures as well.
4. Run the export's scans: asset chart hours, verbatim lines of withheld files,
   numbers shared with the engine's tables, and a secret scan
   (`gitleaks dir --redact .`).
5. Run the tests and the production build as `.github/workflows/checks.yml`
   does.
6. Inspect `git diff --cached`. Update `public-files.json` **only after
   review**: it is an exact file-and-hash manifest, not an automatic sync list.
7. Run `python3 scripts/check-public-boundary.py`, and scan the new Git history
   as well (`gitleaks git --redact .`).
8. Push only to `agacja/AstradiaPublic`. The optional local pre-push hook checks
   that destination and runs the boundary check. Ask the owner to review changes
   to the approved manifest or publication checks.

The manifest excludes itself to avoid a recursive hash; review its changes
directly. It includes the publication checker and CI workflow so changes to
those controls are visible in the same review. CI checks the public state after
push; **it cannot undo a disclosure already pushed to a public repository**.
Local inspection and scanning before publication are required.

No checker can prove that arbitrary new code contains no proprietary ideas.
The protection is conservative selection, fresh history, explicit scope, and
human review supported by automated checks. There is deliberately no automatic
private-to-public synchronization job.
