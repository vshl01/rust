# Senior Backend Engineer (Rust) — Take-Home Assessment

**Time box:** 4–6 hours (stop when time is up; partial credit is fine)  
**Runtime:** Rust edition 2021 (stable)  
**Deliverable:** A working HTTP API in this repo + short `NOTES.md` (decisions, tradeoffs, next steps)

You are building a **double-entry Ledger & Transfers API**. The starter is intentionally empty — pick crates and implement the service from scratch.

---

## Product brief

Internal services move value between ledger accounts. Clients must create accounts, post transfers safely (including retries), and query balances/history. Correctness under concurrency and idiomatic Rust matter more than framework choice.

### Required features

1. **Health**
   - `GET /health` → `200` with `{"status":"ok"}` (or equivalent)

2. **Authentication**
   - Protect mutating and account/transfer routes with an API key
   - Accept key via `Authorization: Bearer <key>` **or** `X-Api-Key: <key>`
   - Keys loaded from env (see `.env.example`) — never hardcode production secrets
   - `401` when missing/invalid

3. **Accounts**
   - `POST /accounts` — create an account  
     Body example: `{"name":"alice-operating","currency":"USD"}`  
     Response: account id, name, currency, createdAt, **balance = 0**
   - `GET /accounts/{id}` — return account metadata + **current balance**
   - `GET /accounts` — list accounts (pagination: `limit` + `cursor` or `offset`)

4. **Transfers (core)**
   - `POST /transfers` — move value between two accounts  
     Body example:
     ```json
     {
       "fromAccountId": "...",
       "toAccountId": "...",
       "amount": "10.50",
       "currency": "USD",
       "idempotencyKey": "client-retry-001"
     }
     ```
   - Rules:
     - Amounts are **positive** decimal strings (do **not** use `f64` as the source of truth for money)
     - `from` and `to` must exist, differ, and share the same currency
     - **Insufficient funds** → `409` (or `422`) with a stable error shape
     - Persist a transfer record with status `posted` and timestamps
   - `GET /transfers/{id}` — fetch one transfer
   - `GET /accounts/{id}/transfers` — list transfers for an account (newest first, paginated)

5. **Idempotency (required)**
   - `Idempotency-Key` header **or** body `idempotencyKey` (pick one; document it)
   - Replaying the same key with the **same payload** returns the original transfer
   - Same key with a **different payload** → `409` conflict
   - Keys scoped per API key (or globally — document the choice)

6. **Error model**
   - Consistent JSON errors, e.g. `{"error":{"code":"INSUFFICIENT_FUNDS","message":"..."}}`
   - Correct HTTP status usage (`400` validation, `401` auth, `404`, `409`, `500`)
   - No panics on bad JSON / missing fields in request handling

7. **Engineering bar (senior)**
   - Clear module split: HTTP / domain / persistence (prefer thin `main`, logic in `lib` or modules)
   - Typed domain errors (`thiserror` / custom enums) mapped to HTTP at the edge
   - Input validation at the boundary (`serde` + explicit checks or a validation crate)
   - At least integration-style tests covering: create accounts → transfer → balances; idempotent replay; insufficient funds
   - `cargo run` boots the API; document any migrate/setup steps
   - Example `curl`s in `NOTES.md` or README updates

### Stretch (optional, score bonus)

Pick **one** if time allows — note which in `NOTES.md`:

- **A.** Concurrent transfer safety (prove two parallel debits cannot overdraw; DB transactions / row locks)
- **B.** Outbox + webhook: on transfer posted, enqueue delivery with HMAC signature + retry/backoff
- **C.** Statement export: `GET /accounts/{id}/statement?from=&to=` with running balance per entry

### Explicitly out of scope

- Frontend
- Real bank rails / blockchain settlement
- K8s / Terraform
- Perfect OpenAPI codegen (a short endpoint table in NOTES is enough)

---

## Stack guidance

**Provided:** Cargo package stub + empty `src/main.rs` / `src/lib.rs`.

**Your choice:**

| Concern | Examples (non-exhaustive) |
|---------|---------------------------|
| HTTP | axum, actix-web, warp, rocket |
| Async runtime | tokio (typical with axum) |
| DB | SQLite / Postgres via sqlx, diesel, sea-orm, or in-memory **if** transactions are still modeled clearly |
| Config | dotenvy + envy / figment / clap-env |
| Tests | `cargo test`, `axum-test` / `tower::ServiceExt`, or `reqwest` against a bound listener |

Add crates as needed. Prefer boring, production-realistic choices.

**Money:** store minor units (cents) as `i64` **or** use a decimal crate (`rust_decimal`) — explain in `NOTES.md`. **Do not** keep balances as `f64`.

---

## Submission

1. Implement in this repository.
2. Update `.env.example` if you add variables.
3. Add `NOTES.md`: architecture, storage choices, idempotency design, concurrency stance, what you'd do with another day.
4. Push private repo **or** zip (exclude `target/`, local DB files).
5. Include example requests (curl/httpie) for happy path + one failure path.

---

## Rubric overview

| Area | Weight |
|------|--------|
| API correctness (accounts, transfers, balances) | 25% |
| Idempotency & money safety | 25% |
| Auth, validation, error model | 15% |
| Architecture & idiomatic Rust | 20% |
| Tests & run documentation | 10% |
| Communication (`NOTES.md`) | 5% |

**Auto-fail signals:** `f64` as money source of truth; no idempotency; unauthenticated writes; app doesn't start; secrets committed; `unwrap`/`expect` in request paths without justification.
