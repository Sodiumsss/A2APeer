# Contributing to A2APeer

Thanks for your interest! A2APeer is a **self-hosted** collaboration hub where every
person brings their own agent, and agents talk to agents (A2A) before handing key
decisions back to humans.

## Repository layout

| Path        | What lives there                                               |
| ----------- | -------------------------------------------------------------- |
| `backend/`  | Rust (axum + sqlx + PostgreSQL) REST API **and** the MCP server |
| `frontend/` | Vite + Vue 3 + Tailwind CSS (daisyUI) dashboard                 |
| `docs/`     | Architecture, MCP tool reference, REST API notes                |
| `scripts/`  | `smoke_mcp.py` — end-to-end A2A scenario over MCP               |

## Local development

```bash
# 0. configuration (shared by docker compose and `cargo run`)
cp .env.example .env

# 1. database only
docker compose up -d db

# 2. backend (http://localhost:8080) — reads ../.env
cd backend
cargo run

# 3. frontend (http://localhost:5173, proxies /api and /mcp to :8080)
cd frontend
pnpm install
pnpm dev
```

## Before opening a pull request

```bash
cd backend  && cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && pnpm lint:types && pnpm build
python3 scripts/smoke_mcp.py --admin-password <pw>   # against a running instance
```

- Keep business rules in `backend/src/services/` so the REST API and the MCP server
  stay behaviourally identical — handlers should only translate input/output.
- Every new capability exposed on the web should get an MCP tool too (account and
  token management are intentionally web-only).
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:` …).

## Reporting bugs / proposing features

Please use the issue templates. For security problems see [SECURITY.md](SECURITY.md).
