# Nexzonia

A game that makes software engineering thrilling again. You're the on-call engineer for Nex, a city in the world of Nexzonia that runs on Rust. Its services break with bugs that broke real systems (rounding money, mixed-up units, the surname "Null", Y2K, leap years). Read what the service must do, watch live requests fail, fix the Rust, and verify every request before the city loses trust. Every fix makes Nex grow.

Old Town, the first district, is free. Harbor and the districts after it come with Nexzonia Pro. No install and no prior coding needed.

## Layout

- `levels/`: the puzzles. `levels.toml` holds each level's real Rust code; `build.rs` compiles every combination of the player's choices, so the code you read is the code that runs. `cargo test -p nex-levels` checks every level starts broken and has exactly one fix.
- `game/`: the Bevy client (city, panel, rules), compiled to WebAssembly. Art: Kenney (CC0), see `game/assets/CREDITS.md`.
- `server/`: the Rust game server, a Cloudflare Worker for `/api/*`: Google and GitHub sign-in, cloud saves in D1 (`server/migrations/`), and the Pro pass through Stripe. `server/src/rules.rs` holds its tested decisions (Stripe signatures, merging saves).
- `web/`: the game page, the account page (sign-in, Pro, subscription) and `build.sh`, which builds `dist/`.

## Build and play

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
web/build.sh web-dev
python3 -m http.server -d dist 8000
```

`web/build.sh` with no argument makes the small release build (needs `npx` for wasm-opt).

## Deploy

Every push to `main` runs `.github/workflows/deploy.yml`: tests, release build, database migrations, then `wrangler deploy` to Cloudflare. `wrangler.jsonc` serves `dist/` at [nexzonia.com](https://nexzonia.com) and runs the server for `/api/*`. GitHub needs two repository secrets: `CLOUDFLARE_API_TOKEN` (Account: Workers Scripts Edit and D1 Edit; Zone nexzonia.com: Workers Routes Edit) and `CLOUDFLARE_ACCOUNT_ID`.

## Server setup (once)

1. **Google sign-in**: Google Cloud console, APIs & Services, Credentials, create an OAuth client ID (Web application) with the redirect URI `https://nexzonia.com/api/auth/google/callback`. Publish the OAuth consent screen so anyone can sign in.
2. **GitHub sign-in**: GitHub, Settings, Developer settings, OAuth Apps, new app with homepage `https://nexzonia.com` and callback `https://nexzonia.com/api/auth/github/callback`.
3. **Stripe** (test mode first): create a "Nexzonia Pro" product with a monthly and a yearly recurring price. Add a webhook endpoint `https://nexzonia.com/api/stripe/webhook` for `checkout.session.completed`, `customer.subscription.created`, `customer.subscription.updated` and `customer.subscription.deleted`. Save the customer portal settings once (Settings, Billing, Customer portal).
4. **Worker secrets**: Cloudflare dashboard, Workers & Pages, nexzonia, Settings, Variables and Secrets, add each as type Secret: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET`, `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET`, `STRIPE_PRICE_MONTHLY`, `STRIPE_PRICE_YEARLY`. Going live later means swapping the Stripe values for live ones; no code changes.

Locally, put the same names in `.dev.vars` (git-ignored) and run `npx wrangler dev` after `web/build.sh`.

Agents: see [AGENTS.md](AGENTS.md).
