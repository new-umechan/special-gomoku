# 共通ゲームエンジン

Rust コアをブラウザの WASM、アリーナの審判、参加者 SDK で共有する。`Game` は状態・山札・乱数を対局ごとに保持する。`Observation` は公開用で、合法手を列挙・検証できる。描画イベント付きの処理と、探索用の軽量な処理は同じ着手処理を使う。

## ビルドと検証

```sh
cargo test --locked --manifest-path engine/Cargo.toml --all-features
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.126 --locked
engine/build-wasm.sh
node engine/tests/wasm-smoke.mjs
```

生成された WASM と JS は `engine/pkg/` に含める。更新時は Rust 1.96.0 でビルドする。

Python SDK は `pip install ./engine` でビルドできる。開発用には `maturin develop --manifest-path engine/Cargo.toml --features python` も使える。C/C++ 向けには `cargo build --release --manifest-path engine/Cargo.toml --features c-api` で作るライブラリと [special_gomoku.h](include/special_gomoku.h) を使う。SDK の未配布環境ではソースからビルドする。

Node.js では `engine/pkg/special_gomoku_engine.js` から `init` と `Simulation` をインポートし、`init({module_or_path: wasmBytes})` に付属 WASM のバイト列を渡す。ブラウザは `init()` で初期化する。

## 探索 API

シミュレーターの初期化には次のいずれかを JSON で渡す。JSON は初期化と観測の取り出しに使い、探索中は小さな整数配列で操作する。

- 自己対戦では `{"decks":[{"plain":24},{"plain":24}]}` とシード。
- 公開局面の分岐では `{"position":<審判から受け取った公開局面>,"bags":[<黒の仮の山札>,<白の仮の山札>]}` とシード。山札には能力 ID を引く順に並べる。仮定は参加者が指定する。

`duplicate` で状態を複製し、`legal_move_words` で合法手を得て、`step` で仮想着手する。山札が不要な合法手生成は公開局面から `legal_moves` を呼べる。`Simulations` は独立した複数の局を一括で進める。`rollouts` は明示したシードでランダム着手を繰り返し、終局コードを返す。対戦プロトコルはアリーナ側の README を参照。

| データ | 配列の構成 |
| --- | --- |
| 着手 | `[slot, x, y, target_x, target_y]`。対象なしは末尾2つを `-1` にする |
| 盤面・手札 | 121マスを行優先で並べ、石ごとに能力、色、所有者、増殖の経過、爆弾の残りを格納する。空きマスは能力が `-1`。末尾12要素は手番、封印、連続手、手数、終局コード、予約値、黒の手札3枠、白の手札3枠 |
| コード | 色は黒 `0`、白 `1`、なし `-1`。能力番号は Rust の `Ability::ALL` の並び。未終局 `0`、黒／白の五目勝ち `1`／`2`、黒／白の旗勝ち `3`／`4`、引き分け `5`。一括操作では不正手または未完了の試行を `-1` で表す |

## 探索の計測

Rust のマイクロベンチマークは `cargo run --release --manifest-path engine/Cargo.toml --example search_bench` で実行できる。合法手を用意した状態から分岐を繰り返す場合、短いランダムロールアウトをまとめる場合、独立した環境をまとめて進める場合を計測する。

## 通常テストと大規模検証

ゲームリポジトリのルートで実行する。差分テストは旧実装のコミットを `git show` で読むため、履歴を含むチェックアウトを使う。

```sh
cargo test --locked --manifest-path engine/Cargo.toml --all-features
engine/tests/validate-sdk.sh
```

通常の差分試験は64局と44個別局面。大規模試験では2,000局、能力ペアの配置と連続着手、はてなの全抽選候補をカバーする。いずれも合法手を1件ずつ比較する。SDK 検証では共通入力から生成した Rust の結果を WASM・Python・C ABI と照合する。

```sh
engine/tests/validate-sdk.sh --large
cargo test --locked --release --manifest-path engine/Cargo.toml --test independence -- --ignored --nocapture
```

ブラウザの通常試験は対人戦の勝利、CPU Worker の応答、ローカル通信を使ったオンライン対戦の同期を確認する。実ネットワークを使う場合は `npm --prefix engine/tests/browser run test:live` で、2画面を固有のあいことばで接続する。性能比較には `npm --prefix engine/tests/browser run bench` を使う。同じ探索コードを使い、旧 JSON 経路を再現する試験用接続と、新しいハンドル経路で同じ局面の着手と時間を比較する。旧版のチェックアウトを使う場合は `run bench -- /path/to/baseline` とし、該当版が使用する WASM も用意する。SDK のマイクロベンチマークは `engine/tests/validate-sdk.sh --bench` で実行できる。

## Mac 向け SDK

Apple Silicon は `arm64`、Intel Mac は `x86_64` 向けの成果物を使う。`uname -m` でアーキテクチャを確認できる。Rosetta で動く Python を使う場合は、その Python のアーキテクチャに合う wheel を選ぶ。ブラウザ・Node.js 向け WASM は両方で共通。

配布する場合は `macOS SDK` GitHub Actions の `special-gomoku-sdk-macos-arm64` と `special-gomoku-sdk-macos-x86_64` から wheel、C SDK、WASM と Rust ソースを含む共通 SDK、`SHA256SUMS` を取得する。通常の pull request での検証に加え、手動実行と `sdk-v*` タグでも成果物が生成される。

ローカルでビルドする場合は Rust 1.96.0、Python 3.10 以上、Node.js 22、Xcode Command Line Tools を用意し、ゲームリポジトリのルートで次を実行する。

```sh
python3 -m venv .venv-sdk
. .venv-sdk/bin/activate
python -m pip install 'maturin>=1.8,<2'
PYTHON=python engine/build-native-sdk.sh
cd "engine/dist/Darwin-$(uname -m)"
shasum -a 256 -c SHA256SUMS
python -m pip install ./*.whl
sdk_dir=$(mktemp -d)
tar -xzf ./special-gomoku-c-sdk-*.tar.gz -C "$sdk_dir"
cd ../../..
PYTHON=python GOMOKU_USE_INSTALLED_WHEEL=1 GOMOKU_C_SDK_DIR="$sdk_dir" engine/tests/validate-sdk.sh
```

C/C++ ではアーカイブを展開し、`include/` と `lib/` をコンパイラへ指定する。動的ライブラリを探す場所は `-Wl,-rpath,/absolute/path/to/lib` で指定できる。`engine/tests/c-smoke.c` は公開ヘッダーでコンパイルし、ライブラリをリンクして複製と着手を確認する最小例。
