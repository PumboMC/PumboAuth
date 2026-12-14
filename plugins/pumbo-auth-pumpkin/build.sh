#!/usr/bin/env bash
# Builds PumboAuth for Pumpkin into dist/ at the workspace root:
#   dist/PumboAuth-26.4.wasm -> Pumpkin 0.3.0+26.4-26.70 (Minecraft 26.4, plugin API 0.2)
# Pumpkin links plugins against WASI 0.3, so the target is wasm32-wasip3.
set -euo pipefail
cd "$(dirname "$0")/../.."
TARGET=wasm32-wasip3
PKG=pumbo-auth-pumpkin
OUT=pumbo_auth_pumpkin.wasm
API=0.3.0+26.4-26.70
mkdir -p dist

cargo build -p "$PKG" --release --target "$TARGET"
cp "target/$TARGET/release/$OUT" dist/PumboAuth-26.4.wasm

# The file names the api it was built against in its panic locations; a file
# with another api would not load on this Pumpkin.
if ! grep -qaF "pumpkin-plugin-api-$API/" dist/PumboAuth-26.4.wasm; then
  echo "dist/PumboAuth-26.4.wasm is not built against pumpkin-plugin-api $API" >&2
  exit 1
fi
# Pumpkin links WASI 0.3 only: a file that imports a WASI 0.2 interface (a
# dependency built for WASI preview 1 or 2) does not load.
if grep -qaE 'wasi:[a-z-]+/[a-z-]+@0\.2\.' dist/PumboAuth-26.4.wasm; then
  echo "dist/PumboAuth-26.4.wasm imports WASI 0.2, which Pumpkin 0.3.0 does not provide" >&2
  exit 1
fi
ls -l dist/PumboAuth-*.wasm
