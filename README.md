# Nexzonia

A game that makes software engineering thrilling again. You're the on-call engineer for Nex, a city in the world of Nexzonia that runs on Rust. Its services break with bugs that broke real systems (rounding money, mixed-up units, the surname "Null", Y2K, leap years). Read what the service must do, watch live requests fail, fix the Rust, and verify every request before the city loses trust. Every fix makes Nex grow.

Old Town, the first district, is free. No install and no prior coding needed.

## Layout

- `levels/`: the puzzles. `levels.toml` holds each level's real Rust code; `build.rs` compiles every combination of the player's choices, so the code you read is the code that runs. `cargo test -p nex-levels` checks every level starts broken and has exactly one fix.
- `game/`: the Bevy client (city, panel, rules), compiled to WebAssembly. Art: Kenney (CC0), see `game/assets/CREDITS.md`.
- `web/`: the page and `build.sh`, which builds `dist/` for static hosting.

## Build and play

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
web/build.sh web-dev
python3 -m http.server -d dist 8000
```

`web/build.sh` with no argument makes the small release build (needs `npx` for wasm-opt).

## Deploy

Every push to `main` runs `.github/workflows/deploy.yml`: level tests, release build, then `wrangler deploy` to Cloudflare (`wrangler.jsonc` serves `dist/` as static files at [nexzonia.com](https://nexzonia.com) and www.nexzonia.com). It needs two repository secrets: `CLOUDFLARE_API_TOKEN` (with Workers Scripts Edit on the account and Workers Routes Edit on the nexzonia.com zone) and `CLOUDFLARE_ACCOUNT_ID`.

Agents: see [AGENTS.md](AGENTS.md).
