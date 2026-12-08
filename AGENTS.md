# Weighted Score Tracker

Rust 1.100（edition 2024）と egui / eframe を使い、スコアを記録して減衰率付き加重平均を表示するデスクトップアプリ。
Dev Container は `.devcontainer/Dockerfile` の `rust:1.100-slim-trixie` を使う。`rustfmt`、`clippy`、`cargo-nextest`、`cargo-deny` を備え、`x86_64-pc-windows-gnu` ターゲットと `mingw-w64` で Windows 向けにクロスビルドできる。

## 層ごとの責務と依存方向

| 層 | 責務 | 許可するプロジェクト内依存 | 許可する外部クレート |
| --- | --- | --- | --- |
| `domain/` | ドメインモデル、業務ルール、入力の検証 | なし | `serde`、`chrono` |
| `application/` | ユースケースと永続化ポート | `domain` | `num-format` |
| `infrastructure/` | 永続化ポートの実装 | `application`、`domain` | `serde_json` |
| `ui/` | 画面の描画とユーザー入力の受付 | `domain` | `eframe`、`egui_plot`、`serde`、`chrono`、`num-format` |

`main.rs` と `app.rs` は Composition Root として各層を組み立てる。

## コードの構成とコメント

- `impl` や複数関数を持つモジュールでは、コンストラクタ（`new`、`with_defaults`、`open` など）を先頭に置き、残りを具体的な機能・役割ごとにまとめる。可視性だけの区分や「内部ロジック」のような総称による区分は避ける。
- 複数の機能・役割を持つ `impl` やモジュールは、具体的な見出しコメントの上下を `// =================================================================` で同じインデントで囲む。単一の役割を担う小さな型・モジュールには区切りを省ける。
- 論理演算（`&&` / `||`）の連結は 2 条件を理想（やむを得ない場合でも最大 3 条件）とし、早期 return やヘルパーへ分割する。項目識別や分岐状態は生の文字列・マジックナンバーではなく、`ItemKey` / `ItemKeyRef` や専用 `enum` のような型で表現する。
- 分割・共通化は責務と変更理由で判断し、見た目が似ていても業務上の意味が異なる処理（例: 追加フォームと編集フォームのレイアウトなど）は無闇に統合しない。
- 単行コメントにはコードから読み取れない意図、不変条件、制約を記す。処理の自明な言い換えは避ける。

## 安全性と互換性

- `unsafe_code = "forbid"` を適用し、`unsafe` コードや lint の抑制を追加しない。
- `scores_data.json` の保存形式と `eframe::Storage` のキーの後方互換性を保つ。

## 検証とビルド

通常の検証は次のスクリプトを使う。成功時は要約のみ、失敗時は該当するエラーを表示する。

| 用途 | Windows PowerShell 5.1 | Linux Dev Container |
| --- | --- | --- |
| 整形、Clippy、テスト、依存関係 | `powershell -ExecutionPolicy Bypass -File scripts/verify.ps1` | `bash scripts/verify.sh` |
| 層間参照と unsafe lint 抑制の確認 | `powershell -ExecutionPolicy Bypass -File scripts/check-structure.ps1` | `bash scripts/check-structure.sh` |
| `dist/WeightedScoreTracker.exe` の作成 | `powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1` | `bash scripts/build-windows.sh` |

- 検証工程を省くには `-SkipFmt`、`-SkipClippy`、`-SkipTest`、`-SkipDeny`（Linux は `--skip-fmt`、`--skip-clippy`、`--skip-test`、`--skip-deny`）を使う。nextest がなければ `cargo test` を使う。cargo-deny の導入を必須にするには `-RequireDeny`（Linux は `--require-deny`）を使う。
- 構造チェックを追加するには `-CheckDocs`、`-CheckHeaders`、`-CheckUnsafeLint`（Linux は `--check-docs`、`--check-headers`、`--check-unsafe-lint`）を使う。
- Windows のビルドはホストターゲットを使う。変更する場合は `-Target x86_64-pc-windows-gnu` のように指定する。Linux のビルドは `x86_64-pc-windows-gnu` を使う。
