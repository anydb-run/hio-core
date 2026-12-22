# hio_macro

hio のプロセスマクロ crate。`async fn` を直接実行可能なエントリポイントまたはテストに組み立てる。

マクロはコンパイル時にアトリビュートと関数シグネチャを解析し、同期ラッパー関数に展開する。内部では元の非同期関数本体を保持し、外部ではコア数と実行モードに応じてランタイムを構築して駆動する。アトリビュートやシグネチャが不正な場合、マクロはエラーが発生したトークンの位置に `compile_error!` を生成する。

## 主な特徴

- 外部マクロライブラリに依存しない：トークン解析と再帰降下法解析は標準ライブラリの `proc_macro` のみを使用し、`syn` や `quote` などのライブラリに依存しない。
- パーサーは独立してテスト可能：`src/parse/` ではジェネリックでスパンと生トークンを抽象化し、テストは `tests/parse.rs` にあり、`proc_macro` サーバーから独立して実行できる。
- コンパイル時のアトリビュート解析：`core_cnt`、`mode`、`mock`、`crate` を項目ごとに検証し、重複・未知・不正な値を持つアトリビュートは該当トークンの位置でエラーを報告する。
- シングルコアと対称マルチコア：`master` は 1 つのコーディネーターコア上で future を駆動し、結果をそのまま返す。`each` は各コアで future を 1 つずつ実行し、各コアの結果を集約する。
- モックドライバーによるテスト：`mock = true` で決定的な `hio_mock::MockDriver` を使用し、OS スケジューラーを介さずにテストを実行できる。

## ファイル構成

- `src/lib.rs`：`main` と `test` の 2 つのプロセスマクロエントリポイント、トークン保持、コードスニペットの発行と展開ロジック。
- `src/parse/`：純 Rust の再帰降下法パーサー。`mod.rs` がトークンモデルと共通ヘルパーを定義し、`attr.rs` がアトリビュートパラメータを解析、`item.rs` が `async fn` を解析する。対外にはアトリビュート設定 `AttrCfg`、関数記述 `FnSpec`、スパン付きエラー `ParseErr` を提供する。

## 使い方とインターフェース

`#[hio::main]` と `#[hio::test]` は [hio](https://docs.rs/hio) ファザード crate がデフォルトで有効な `macro` 機能の下で再エクスポートする。直接 `hio_macro::main`、`hio_macro::test` と書くことも可能。

どちらも `async fn` にのみ付与可能で、コンテキスト引数は最大 1 個まで。ジェネリックパラメータ、`where` 句、`self` 受信、`const`・`unsafe`・`extern` 修飾子は受け付けない。

`#[hio::test]` は `#[test]` が欠落している場合に自動付与し、呼び出し側が既に持つアトリビュートと可視性を保持するため、`#[should_panic]` も引き続き有効に働く。

### アトリビュートパラメータ

- `core_cnt = N`：正の整数コア数。10進数、`0x`、`0o`、`0b` 接頭辞および下線区切りに対応；`mode = "each"` でのみ使用可能、`master` 下で `N` を書くと即エラー。
- `core_cnt = "all"`：プラットフォームのトポロジーで許可された全論理コアを使用。`mode = "each"` でのみ使用可能、`master` 下では即エラー。
- `core_cnt = "p_core"`：性能コアを優先的に使用し、性能コアがない場合は許可された全コアにフォールバックする。`master` ではこれを用いてバインドするコアのみを決定し、コア数は常に 1 である。
- `mode = "master"`：デフォルトモード。1 つのコーディネーターコアが 1 つの future を駆動し、その返り値をそのまま返す。
- `mode = "each"`：各コアがそれぞれ 1 つの future を実行し、コア 0 の値を返す。戻り値の型がリテラル `Result<...>` の場合、いずれかのコアが `Err` を返すと全体としてそのエラーを返す。型エイリアスは識別対象に含まれない。
- `mock = true` または単に `mock`：`#[hio::test]` のみで使用可能。`hio_mock::MockDriver` に切り替え、テスト crate は [hio_mock](https://docs.rs/hio_mock) に直接依存する必要がある。`mode = "each"` や `core_cnt` との併用は不可。
- `mock = false`：モックドライバーを明示的に無効にし、プラットフォームランタイムを使用する。
- `crate = <識別子>`：`hio` ファザード crate をエイリアスでインポートした場合、実際の識別子を指定する。

### シングルコアエントリポイント

```rust
use std::io;

// デフォルトの master モード：1 つのコーディネーターコアが future を駆動し、返り値をそのまま出力
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### 対称マルチコア

```rust
use std::io;

use hio::CoreCtx;

// 4 コアそれぞれが future を実行；コア 0 の値を返し、いずれかのコアでエラーが生じると全体としてエラー
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### モックドライバーによるテスト

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// 決定的ドライバー上で実行、引数は Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### コア毎テスト

```rust
use hio::CoreCtx;

// 各コアがそれぞれ 1 つ実行；CoreCtx は core_idx、cpu、driver() を提供する
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
