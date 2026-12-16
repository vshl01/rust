# Senior Backend (Rust) Assessment — Ledger & Transfers API

Take-home for **senior Rust backend** candidates.

## What's in the box

| Path | Purpose |
|------|---------|
| `ASSIGNMENT.md` | Candidate brief, API requirements, rubric overview |
| `EVALUATION.md` | Interviewer scorecard (**do not send to candidates**) |
| `src/main.rs` | Empty shell — candidates build from here |
| `src/lib.rs` | Optional library root |
| `Cargo.toml` | Package stub (no web/db deps preinstalled) |
| `.env.example` | Env template |

Candidates choose axum/actix/etc. and persistence themselves.

## Candidate quick start

```bash
cp .env.example .env
cargo run
cargo test
```

Read `ASSIGNMENT.md` before coding. Requires a recent stable [Rust toolchain](https://rustup.rs/).

## Hiring team — packaging

1. Remove `EVALUATION.md` from the zip/repo you share.
2. Time box: **4–6 hours**.
3. Sibling of the Node/Go ledger assessments (same product brief, Rust stack).

## Local note

This packaging machine may not have `rustc`/`cargo` installed; candidates run Rust locally.
