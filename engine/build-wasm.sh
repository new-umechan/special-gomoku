#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")"
cargo_dir=${CARGO_HOME:-"$HOME/.cargo"}
RUSTFLAGS="--remap-path-prefix=$cargo_dir=/cargo" cargo build --locked --release --target wasm32-unknown-unknown --features wasm
wasm-bindgen --target web --out-dir pkg target/wasm32-unknown-unknown/release/special_gomoku_engine.wasm
printf '%s\n' '{"type":"module"}' > pkg/package.json
