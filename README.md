# Milwhy Launcher Ecosystem

- `website/` - Landing page, interactive demo, legal docs, and account/skin portal (`account.html`, `skinview3d`). Served by the FastAPI backend at `https://milwhy.lol`.
- `backend/` - FastAPI + WebSocket backend (`Argon2id`, JWT + rotating `refresh_token`, rate limiting, PNG skin sanitization, PostgreSQL via `psycopg`, S3/Cloudflare R2 storage adapter, `GET /health`, `WS /ws/presence`).

## Domain migration

The canonical domain is `https://milwhy.lol`. The Render service keeps the legacy address `https://milwhy-launcher-api.onrender.com` active, so already installed launcher builds and old bookmarks continue to work without updating. The legacy web hosts redirect to `https://milwhy.lol` in the browser, while API calls to the legacy address stay operational for old launcher versions.

Production environment variables on the existing Render service must include:

- `PUBLIC_BASE_URL=https://milwhy.lol`
- `CORS_ORIGINS=https://milwhy.lol,https://www.milwhy.lol,https://milwhy-launcher-api.onrender.com,https://m1lwh.github.io`

Keep the same Render service, database, and `JWT_SECRET` so existing launcher sessions remain valid. Do not create a replacement service for the migration.

DNS for `milwhy.lol` is managed through Vercel DNS:

- Nameservers: `ns1.vercel-dns.com`, `ns2.vercel-dns.com`
- Apex `A` record: `216.24.57.1`
- `www` `CNAME` record: `milwhy-launcher-api.onrender.com`

## DonationAlerts

The launcher sidebar opens `https://www.donationalerts.com/r/m1lwh` next to the Discord and website icons. The website widget reads `GET /donations/recent` from the same backend. Set `DONATION_ALERTS_TOKEN` in Render to the DonationAlerts widget secret token so the endpoint can load recent donations server side; never put that token in website files. Without the variable the widget shows an empty state and the donation page button still works.

## AI assistant on the website

The website chat widget posts to `POST /ai/chat` on the same backend. Set `GEMINI_API_KEY` in Render to enable answers; `GEMINI_MODEL` defaults to `gemini-3.5-flash-lite`. The assistant only answers questions about Milwhy Launcher, Minecraft and support, and refuses code generation, calculators and off-topic requests. The endpoint is rate limited per IP.
