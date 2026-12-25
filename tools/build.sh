#!/bin/sh
# Builds the web version into dist/. Serve that directory with any static server.
set -eu
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p gng-web
rm -rf dist
mkdir dist
cp web/* dist/
cp target/wasm32-unknown-unknown/release/gng_web.wasm dist/gng.wasm
echo "dist/ ready: $(wc -c < dist/gng.wasm) bytes of WebAssembly"
