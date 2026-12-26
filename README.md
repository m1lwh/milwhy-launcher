# Milwhy Launcher Ecosystem

- `website/` — Landing page, interactive demo, legal docs, and account/skin portal (`account.html`, `skinview3d`). Deployed via GitHub Pages (HTTPS, 24/7).
- `backend/` — FastAPI + WebSocket backend (`Argon2id`, JWT + rotating `refresh_token`, rate limiting, PNG skin sanitization, PostgreSQL via `psycopg`, S3/Cloudflare R2 storage adapter, `GET /health`, `WS /ws/presence`).
