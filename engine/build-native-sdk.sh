#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")"
platform=$(uname -s)
architecture=$(uname -m)
case "$platform" in
    Darwin) library=libspecial_gomoku_engine.dylib ;;
    Linux) library=libspecial_gomoku_engine.so ;;
    *) printf 'Unsupported platform: %s\n' "$platform" >&2; exit 2 ;;
esac
output="$PWD/dist/$platform-$architecture"
mkdir -p "$output" "$output/c-sdk/include" "$output/c-sdk/lib"
python_version=${PYTHON:-python3}
"$python_version" -m maturin build --release --locked --interpreter "$python_version" --out "$output"
if [ "$platform" = Darwin ]; then
    cargo rustc --locked --release --features c-api --target-dir target/c-api --lib -- \
        -C link-arg=-Wl,-install_name,@rpath/libspecial_gomoku_engine.dylib
else
    cargo build --locked --release --features c-api --target-dir target/c-api
fi
cp include/special_gomoku.h "$output/c-sdk/include/"
cp "target/c-api/release/$library" "$output/c-sdk/lib/"
tar -czf "$output/special-gomoku-c-sdk-$platform-$architecture.tar.gz" -C "$output/c-sdk" include lib
mkdir -p "$output/portable/engine"
cp -R pkg "$output/portable/"
cp Cargo.toml Cargo.lock "$output/portable/engine/"
cp -R src "$output/portable/engine/"
tar -czf "$output/special-gomoku-portable-sdk.tar.gz" -C "$output/portable" pkg engine
(
    cd "$output"
    shasum -a 256 -- *.whl ./*.tar.gz > SHA256SUMS
)
printf 'SDK artifacts at %s\n' "$output"
