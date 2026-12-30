#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DIST_DIR="$ROOT_DIR/dist"
MANIFEST="$ROOT_DIR/app/Cargo.toml"

mkdir -p "$DIST_DIR"

echo "Building chemol for Linux (release)..."
cargo build --release --manifest-path "$MANIFEST"
cp "$ROOT_DIR/app/target/release/chemol" "$DIST_DIR/chemol"
chmod +x "$DIST_DIR/chemol"
echo "Linux executable ready: $DIST_DIR/chemol"

WIN_TARGET="x86_64-pc-windows-gnu"
if command -v rustup >/dev/null 2>&1 && rustup target list --installed | grep -q "^${WIN_TARGET}$"; then
    echo "Building chemol for Windows ($WIN_TARGET, release)..."
    cargo build --release --manifest-path "$MANIFEST" --target "$WIN_TARGET"
    cp "$ROOT_DIR/app/target/$WIN_TARGET/release/chemol.exe" "$DIST_DIR/chemol.exe"
    echo "Windows executable ready: $DIST_DIR/chemol.exe"
else
    echo "Skipping Windows build (install target with: rustup target add $WIN_TARGET and mingw-w64)."
fi
