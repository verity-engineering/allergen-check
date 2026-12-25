#!/usr/bin/env bash
# Build the web page version: a static folder that runs entirely in the browser.
#
#   scripts/build-web.sh     ->  dist/web/  and  dist/allergen-check-<version>-web.zip
#
# Upload the folder's contents to any static host (GitHub Pages, Netlify, a web server).
# To change the allergen list, edit data/terms.csv and data/primary.csv on the host.
# Needs: rustup target add wasm32-unknown-unknown
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"

rustup target add wasm32-unknown-unknown >/dev/null
cargo build --release --lib --target wasm32-unknown-unknown

out=dist/web
rm -rf "$out"
mkdir -p "$out/data"
cp src/index.html "$out/index.html"
cp target/wasm32-unknown-unknown/release/allergen_check.wasm "$out/"
cp data/terms.csv data/primary.csv "$out/data/"

(cd dist && rm -f "allergen-check-$version-web.zip" && cd web && zip -qr "../allergen-check-$version-web.zip" .)
ls -l "$out" "dist/allergen-check-$version-web.zip"
