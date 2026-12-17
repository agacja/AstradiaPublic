# server-go — Astradia social service

It serves friends, profiles, consent-based synastry, the wall and track records
behind the Rust API's `/api/social` and `/api/track-record` proxy. The main API
is `server-rust`; there is no Node backend and no Go worker.

This is the public source. How a day is scored for the "today" card and how a
position is attributed to the bot or to the member are withheld: see
`internal/dayscore`, `internal/track/origin.go` and `docs/PUBLIC-BOUNDARY.md`
at the top of the repository.

It shares PostgreSQL and session tokens with the Rust API (`JWT_SECRET`, HS256,
`exp` required). It holds no key that opens a member's trading key: it only
learns whether an account has one.

## Endpoints

| route | auth | purpose |
|---|---|---|
| `GET /healthz`, `GET /version` | none | liveness, deployed commit |
| `GET /metrics` | operator key | Prometheus metrics |
| `/api/social/*` | member session | friends, profiles, synastry, wall, preferences |
| `GET /api/track-record` | member session | the member's trade record |
| `GET /internal/active-traders`, `POST /internal/trades`, `GET /api/me/bot` | bot secret, member session | from before the Rust worker; nothing in this repository calls them |

The bot secret (`x-bot-secret`) and the operator key (`x-operator-key`, header
only) are compared in constant time.

## Run

```sh
cd server-go
DATABASE_URL=… JWT_SECRET=… BOT_INTERNAL_SECRET=… OPERATOR_API_KEY=… go run .
GOWORK=off go test -race ./...
```

The service refuses to start without those four variables, or with a
`JWT_SECRET` shorter than 32 characters. The database tests additionally need
`PLATFORM_TEST_DATABASE_URL` on a disposable loopback PostgreSQL, with a port
other than 5432; they use private schemas and dummy users only.
