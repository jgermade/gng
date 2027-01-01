#!/bin/sh
# Builds the desktop program for this system and packs it with its licenses: packages/gng-NAME.tar.gz
set -eu
name=$1
cd "$(dirname "$0")/.."
cargo build --locked --release -p gng-desktop
rm -rf packages
mkdir -p packages/gng
cp target/release/gng crates/gng-desktop/LICENSE-*.txt packages/gng/
tar -czf "packages/gng-$name.tar.gz" -C packages gng
rm -r packages/gng
echo "packages/gng-$name.tar.gz: $(wc -c < "packages/gng-$name.tar.gz") bytes"
