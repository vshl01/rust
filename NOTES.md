# Ledger & Transfers API: notes

Built with axum, SeaORM and Postgres.
Optional task done: **A, concurrent transfer safety**.

## Run it

You need Rust and Docker.

```bash
cp .env.example .env
docker compose up -d --wait   # Postgres for the app and for the tests
cargo run                     # creates the tables by itself on start
cargo test
```

`.env.example` already has an API key you can use right away. It is only for local testing; make your own with `openssl rand -hex 32` for anything else.

No Docker? Set `DATABASE_URL` and `TEST_DATABASE_URL` to any two Postgres databases.

## Endpoints

Every route except `/health` needs `X-Api-Key: <key>` or `Authorization: Bearer <key>`.

| Route | What it does |
|---|---|
| `GET /health` | Is the app up |
| `POST /accounts` | Create an account with balance 0 |
| `GET /accounts?limit=&offset=` | List accounts, newest first |
| `GET /accounts/{id}` | One account with its balance |
| `POST /accounts/{id}/deposit` | Add money (my addition, see below) |
| `GET /accounts/{id}/transfers?limit=&offset=` | Transfers of one account, newest first |
| `POST /transfers` | Move money: `201` when it moved, `200` for a retry |
| `GET /transfers/{id}` | One transfer |

## Try it

```bash
KEY="X-Api-Key: $(grep '^API_KEYS=' .env | cut -d= -f2 | cut -d, -f1)"   # first key in .env
JSON='content-type: application/json'

curl -X POST localhost:8080/accounts -H "$KEY" -H "$JSON" -d '{"name":"alice","currency":"USD"}'
curl -X POST localhost:8080/accounts -H "$KEY" -H "$JSON" -d '{"name":"bob","currency":"USD"}'

ALICE=paste-first-id
BOB=paste-second-id

curl -X POST localhost:8080/accounts/$ALICE/deposit -H "$KEY" -H "$JSON" -d '{"amount":"100"}'

# Works: 201. Run it again and you get the same transfer with 200.
curl -i -X POST localhost:8080/transfers -H "$KEY" -H "$JSON" \
  -d "{\"fromAccountId\":\"$ALICE\",\"toAccountId\":\"$BOB\",\"amount\":\"10.50\",\"currency\":\"USD\",\"idempotencyKey\":\"demo-1\"}"

# Fails: 409 INSUFFICIENT_FUNDS
curl -i -X POST localhost:8080/transfers -H "$KEY" -H "$JSON" \
  -d "{\"fromAccountId\":\"$ALICE\",\"toAccountId\":\"$BOB\",\"amount\":\"999\",\"currency\":\"USD\",\"idempotencyKey\":\"demo-2\"}"
```

## Architecture

```
src/
  main.rs     reads config, connects, starts the server
  config.rs   settings from env
  http/       routes, API key check, input checks, errors as JSON
  domain/     money parsing, transfer rules, typed errors
  db/         tables, queries, transactions, migrations
```

A transfer goes `http/transfers.rs` → `db/transfer.rs` (transaction) → `domain/transfer.rs` (rules).

## Decisions

**Storage: Postgres with SeaORM.** A ledger needs real transactions and row locks. SeaORM gives both, plus migrations.

**Money: whole cents in `i64`.** Always exact, never a float. The API reads and returns text like `"10.50"`. More than 2 decimals is rejected, never rounded. The cost: every currency is treated as having 2 decimals, which is wrong for JPY or KWD.

**Double entry.** Each transfer row has a `from` and a `to`. Both balances change in the same transaction, so all balances of one currency always add up to 0.

**Deposit endpoint.** The brief starts accounts at 0 but gives no way to add money. Deposits are transfers from a `system-<currency>` account, the only kind that may go below 0. It shows up in `GET /accounts`, and clients can't use it in `POST /transfers`.

**Idempotency.**
- The key is `idempotencyKey` in the body. It is required for transfers and optional for deposits.
- Keys are global, not per API key.
- The key is a unique column on the transfer, saved in the same transaction as the money move.
- Same key and same data returns the first transfer. Different data gives `409`.
- A failed transfer does not use up its key, so the client can add money and retry.

**Concurrency (task A).**
- Both account rows are locked with `SELECT ... FOR UPDATE` before the balance is read, so two transfers can't spend the same money.
- Locks are always taken in id order, so A→B and B→A can't deadlock.
- After waiting for a lock, the key is looked up again, which catches retries sent at the same moment.
- Tests cover all three: 30 parallel transfers with money for 10, 20 parallel retries of one key, and 40 opposite transfers.

## Known limits

- Offset paging can repeat a row if new ones are added while someone is paging.
- All deposits in one currency lock the same system account, so they run one at a time.

## With another day

- Cursor paging
- Idempotency keys per client, and API keys stored as hashes
- Structured logs with request ids, and a clean shutdown
- A job that recalculates balances from the transfers and reports any difference
- Decimals per currency
