# Nexzonia

A game that makes software engineering thrilling again. You're the on-call engineer for Nex, a city in the world of Nexzonia that runs on Rust. Its services break with bugs that broke real systems (rounding money, mixed-up units, the surname "Null", Y2K, leap years). Read what the service must do, watch live requests fail, fix the Rust, and verify every request before the city loses trust. Every fix makes Nex grow.

Old Town, the first district, is free. Harbor and the districts after it come with Nexzonia Pro. No install and no prior coding needed.

## Layout

- `levels/`: the puzzles, checked in Rust. `levels.toml` holds each level's real Rust code; `build.rs` compiles every combination of the player's choices, so the answers the game shows are what the real code returns. `cargo test -p nex-levels` checks every level starts broken and has exactly one fix, and keeps `game/levels.json` (what the game reads) current: when it is stale the test rewrites it and fails, so commit the new file. Rust is a build-time check only; nothing Rust ships.
- `game/`: the JavaScript client on [Three.js](https://threejs.org): `main.js` (the shift's rules and saves), `city.js` (the city), `panel.js` (the engineer's panel) and `buildings.js` (building with stars, shared with the server). Art: Kenney (CC0), see `game/assets/CREDITS.md`.
- `server/`: the game server, a JavaScript Cloudflare Worker for `/api/*`: Google and GitHub sign-in, cloud saves in D1 (`server/migrations/`), and the Pro pass through Stripe. `server/rules.js` holds its tested decisions (Stripe signatures, merging saves).
- `web/`: the game page, the account page (sign-in, Pro, subscription) and `build.sh`, which bundles the game into `dist/` in about a second.

## Build and play

```bash
npm ci
web/build.sh
python3 -m http.server -d dist 8000
```

Tests: `npm test` (game and server rules) and `cargo test -p nex-levels` (the levels). Changing `levels.toml` needs the Rust toolchain; everything else needs only Node.

## Deploy

Every push to `main` runs `.github/workflows/deploy.yml`: the level check, tests, build, database migrations, then `wrangler deploy` to Cloudflare. `wrangler.jsonc` serves `dist/` at [nexzonia.com](https://nexzonia.com) and runs the server for `/api/*`. GitHub needs two repository secrets: `CLOUDFLARE_API_TOKEN` (Account: Workers Scripts Edit and D1 Edit; Zone nexzonia.com: Workers Routes Edit) and `CLOUDFLARE_ACCOUNT_ID`.

## Server setup (once)

1. **Google sign-in**: Google Cloud console, APIs & Services, Credentials, create an OAuth client ID (Web application) with the redirect URI `https://nexzonia.com/api/auth/google/callback`. Publish the OAuth consent screen so anyone can sign in.
2. **GitHub sign-in**: GitHub, Settings, Developer settings, OAuth Apps, new app with homepage `https://nexzonia.com` and callback `https://nexzonia.com/api/auth/github/callback`.
3. **Stripe** (test mode first): create a "Nexzonia Pro" product with a monthly and a yearly recurring price. Add a webhook endpoint `https://nexzonia.com/api/stripe/webhook` for `checkout.session.completed`, `customer.subscription.created`, `customer.subscription.updated` and `customer.subscription.deleted`. Save the customer portal settings once (Settings, Billing, Customer portal).
4. **Worker secrets**: Cloudflare dashboard, Workers & Pages, nexzonia, Settings, Variables and Secrets, add each as type Secret: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET`, `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET`, `STRIPE_PRICE_MONTHLY`, `STRIPE_PRICE_YEARLY`. Going live later means swapping the Stripe values for live ones; no code changes.

Locally, put the same names in `.dev.vars` (git-ignored), then run `npx wrangler d1 migrations apply nexzonia --local` once and `npx wrangler dev` after `web/build.sh`.

Agents: see [AGENTS.md](AGENTS.md).
