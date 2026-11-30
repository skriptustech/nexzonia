#!/usr/bin/env bash
# Builds the web game into dist/, ready to serve as static files (Cloudflare or anything else).
# Takes about a second; run `npm ci` once first.
set -euo pipefail
cd "$(dirname "$0")/.."

rm -rf dist && mkdir dist
npx esbuild game/main.js --bundle --minify --format=esm --target=es2022 --outfile=dist/nex.js --log-level=warning
cp web/index.html web/account.html game/levels.json dist/
cp -r game/assets dist/assets
echo "dist/ ready: $(du -sh dist | cut -f1)"
