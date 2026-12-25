#!/usr/bin/env bash
# Build release packages: one archive per target, each holding the program, the editable
# allergen data (data/terms.csv, data/primary.csv) and a short README.
#
#   scripts/package.sh                 # package for this machine
#   scripts/package.sh <target>...     # cross-build other targets (needs cargo-zigbuild + zig)
#
# Common targets:
#   x86_64-unknown-linux-gnu   aarch64-unknown-linux-gnu
#   x86_64-pc-windows-gnu      (Windows, 64-bit)
#   x86_64-apple-darwin        aarch64-apple-darwin   (macOS Intel / Apple Silicon)
#
# Output: dist/allergen-check-<version>-<target>.{zip,tar.gz}
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
name=allergen-check
version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
host="$(rustc -vV | sed -n 's/^host: //p')"
targets=("$@")
[ ${#targets[@]} -eq 0 ] && targets=("$host")

mkdir -p dist
for target in "${targets[@]}"; do
  echo "==> $target"
  if [ "$target" = "$host" ]; then
    cargo build --release --target "$target"
  else
    rustup target add "$target" >/dev/null
    cargo zigbuild --release --target "$target"
  fi

  exe="$name"
  case "$target" in *windows*) exe="$name.exe" ;; esac

  pkg="$name-$version-$target"
  stage="dist/$pkg"
  rm -rf "$stage"
  mkdir -p "$stage/data"
  cp "target/$target/release/$exe" "$stage/"
  cp data/terms.csv data/primary.csv "$stage/data/"
  cp packaging/README.txt "$stage/README.txt"

  case "$target" in
    *windows*)
      # Windows users expect CRLF in a text file they open in Notepad.
      sed -i 's/$/\r/' "$stage/README.txt"
      (cd dist && rm -f "$pkg.zip" && zip -qr "$pkg.zip" "$pkg") ;;
    *apple*)
      (cd dist && rm -f "$pkg.zip" && zip -qry "$pkg.zip" "$pkg") ;;
    *)
      tar -C dist -czf "dist/$pkg.tar.gz" "$pkg" ;;
  esac
  rm -rf "$stage"
done
ls -lh dist
