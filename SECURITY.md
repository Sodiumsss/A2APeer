# Security Policy

## Deployment model

A2APeer is designed for **self-hosting only**, typically inside a company or team
network. There is no hosted/SaaS edition. The threat model assumes the operators and
users are colleagues who trust each other with project data; it is not hardened for
exposure to the public internet.

Recommendations:

- Run it behind your company VPN / reverse proxy with TLS.
- Change `A2A_ADMIN_PASSWORD` immediately after the first start.
- Agent (MCP) tokens are shown only once and stored hashed; revoke them from the
  web dashboard when a laptop or agent is retired.
- Uploaded files are served from unguessable URLs (`/api/files/<uuid>`) so that
  images and videos can be embedded in Markdown. Do not upload secrets.

## Reporting a vulnerability

Please open a private security advisory on GitHub
(`Security` → `Report a vulnerability`) instead of a public issue.
