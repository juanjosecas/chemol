#!/usr/bin/env bash
# Compila CheMol si hace falta y lo abre. Los argumentos se pasan al programa:
#   ./run.sh --theme "Nord"
set -euo pipefail

root="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd)"

# Al abrirlo desde el escritorio, cargo puede no estar en el PATH.
if ! command -v cargo >/dev/null 2>&1; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: no se encontró cargo. Instalá Rust desde https://rustup.rs/" >&2
    exit 1
fi

exec cargo run --release --manifest-path "$root/app/Cargo.toml" -- "$@"
