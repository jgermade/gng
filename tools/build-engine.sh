#!/bin/sh
# Puts what tools/build.sh left in dist/ together with engine/, as an engine for launchers:
# dist-engine/gng/ and dist-engine/gng.tar.gz. Takes the version, if there is one.
set -eu
cd "$(dirname "$0")/.."
rm -rf dist-engine
mkdir dist-engine
cp -R dist dist-engine/gng
cp -R engine/. dist-engine/gng/
if [ -n "${1:-}" ]; then
  sed -i "s/0\.0\.0-dev/$1/" dist-engine/gng/gng.sdk.js
  grep -q "version = '$1'" dist-engine/gng/gng.sdk.js
fi
tar -czf dist-engine/gng.tar.gz -C dist-engine gng
echo "dist-engine/gng.tar.gz ready: $(wc -c < dist-engine/gng.tar.gz) bytes"
