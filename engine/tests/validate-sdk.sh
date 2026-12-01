#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
case "$(uname -s)" in
    Darwin) library=libspecial_gomoku_engine.dylib; loader=DYLD_LIBRARY_PATH ;;
    Linux) library=libspecial_gomoku_engine.so; loader=LD_LIBRARY_PATH ;;
    *) exit 2 ;;
esac
large=0
benchmark=
for argument do
    case "$argument" in
        --large) large=1 ;;
        --bench) benchmark=--bench ;;
        *) printf 'Unknown argument: %s\n' "$argument" >&2; exit 2 ;;
    esac
done
if [ "$large" = "1" ]; then
    GOMOKU_SDK_CASES="$scratch/cases.jsonl" cargo test --locked --release --test parity agrees_with_legacy_javascript_at_scale -- --ignored --exact --nocapture
else
    GOMOKU_SDK_CASES="$scratch/cases.jsonl" cargo test --locked --test parity agrees_with_legacy_javascript -- --exact --nocapture
fi
if [ -n "${GOMOKU_C_SDK_DIR:-}" ]; then
    c_include="$GOMOKU_C_SDK_DIR/include"
    c_lib="$GOMOKU_C_SDK_DIR/lib"
else
    cargo build --locked --release --features c-api --target-dir target/c-api
    c_include="$PWD/include"
    c_lib="$PWD/target/c-api/release"
fi
cc -std=c11 -Wall -Wextra -Werror -I "$c_include" tests/c-smoke.c -L "$c_lib" -lspecial_gomoku_engine -o "$scratch/c-smoke"
env "$loader=$c_lib" "$scratch/c-smoke"
c++ -x c++ -std=c++17 -Wall -Wextra -Werror -I "$c_include" tests/c-smoke.c -L "$c_lib" -lspecial_gomoku_engine -o "$scratch/cpp-smoke"
env "$loader=$c_lib" "$scratch/cpp-smoke"
node tests/sdk-parity.mjs "$scratch/cases.jsonl" $benchmark
python_version=${PYTHON:-python3}
if [ "${GOMOKU_USE_INSTALLED_WHEEL:-}" = "1" ]; then
    "$python_version" tests/sdk-parity.py "$scratch/cases.jsonl" "$c_lib/$library" $benchmark
else
    cargo build --locked --release --features python --target-dir target/python
    ln -s "$PWD/target/python/release/$library" "$scratch/special_gomoku_engine.so"
    "$python_version" tests/sdk-parity.py "$scratch/cases.jsonl" "$c_lib/$library" "$scratch/special_gomoku_engine.so" $benchmark
fi
