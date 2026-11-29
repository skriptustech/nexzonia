#!/usr/bin/env bash
# Builds the web game into dist/, ready to serve as static files (Cloudflare or anything else).
#   web/build.sh          release: smallest download, about 15 minutes from scratch
#   web/build.sh web-dev  local testing: about 10 seconds after the first build
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${1:-release}"

cargo build -p nex --profile "$profile" --target wasm32-unknown-unknown
rm -rf dist && mkdir dist
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
  --out-dir dist --out-name nex "target/wasm32-unknown-unknown/$profile/nex.wasm"

if [ "$profile" = release ]; then
  npx --yes -p binaryen@132 wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
    --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue \
    -o dist/nex_bg.opt.wasm dist/nex_bg.wasm
  mv dist/nex_bg.opt.wasm dist/nex_bg.wasm
  # Cloudflare serves static files up to 25 MiB each.
  size=$(stat -c %s dist/nex_bg.wasm)
  if [ "$size" -gt $((25 * 1024 * 1024)) ]; then
    echo "dist/nex_bg.wasm is $size bytes, over Cloudflare's 25 MiB limit" >&2
    exit 1
  fi
fi

cp web/index.html web/account.html dist/
cp -r game/assets dist/assets
echo "dist/ ready: $(du -sh dist | cut -f1)"
