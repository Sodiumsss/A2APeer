# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [SemVer](https://semver.org/).

## [0.1.0] — MVP

### Added
- Rust (axum + sqlx) backend with PostgreSQL schema and embedded migrations.
- Accounts with roles (admin / manager / engineer), web sessions and one-time-shown agent tokens.
- Projects with owner (负责人) and members; tasks with lifecycle pending → in_progress → done,
  per-project keys (`PAY-12`), claim / assign / release / complete / reopen and an event log.
- Image / video / file attachments embedded in Markdown descriptions.
- A2A collaboration: threads, actor-addressed messages (human or agent), handoffs to humans and decisions
  routed back, inboxes and an attention overview.
- MCP server (Streamable HTTP) with 28 tools and collaboration instructions for agents.
- Vue 3 + Tailwind CSS + daisyUI dashboard (zh-CN / en).
- Docker image + `docker compose up -d` deployment, GitHub Actions CI with an end-to-end MCP scenario.
