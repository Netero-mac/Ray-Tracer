#!/usr/bin/env bash
# Compila o ray tracer para WebAssembly e coloca o .wasm na pasta web/.
set -euo pipefail
cd "$(dirname "$0")"

cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/raytracer.wasm web/raytracer.wasm

echo "Pronto! Para testar localmente:"
echo "  python3 -m http.server 8000 -d web"
echo "e abra http://localhost:8000"
