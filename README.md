# Weighted Score Tracker

日々のスコアを記録し、減衰率（Decay Rate）を用いた時系列加重平均を算出・可視化するRust製GUIソフトウェア。

## 概要

単純な算術平均ではなく、最新のデータに高い重みを、過去のデータに低い重みを割り当てるアルゴリズムを採用しています。これにより、過去の記録の影響を徐々に減衰させ、現在のパフォーマンス傾向を定量的に評価します。

## 主な機能

  * **データ管理**:
      * カテゴリと項目の2階層構造によるデータ整理。
      * データの永続化（`scores_data.json` への自動保存）。
      * 項目のサブタイトルと、複数付与できる色付き共有タグ。
      * 項目は最近更新順または名前順、カテゴリは最近更新順による並び替え。
  * **計算ロジック**:
      * 項目ごとに設定可能な減衰率（0.01 - 1.00）。
      * スコアの登録順序に基づく重み付け計算。
  * **可視化 (GUI)**:
      * `egui` フレームワークによるデスクトップUI。
      * カテゴリ名・項目名・サブタイトル・タグ名を対象とした検索とタグ絞り込み。
      * 棒グラフ描画：各スコアの「重み」を棒の横幅（太さ）として表現。
      * 加重平均値のガイドライン表示。
  * **編集機能**:
      * カテゴリ/項目の追加・削除。
      * コンテキストメニュー（右クリック）による一括編集（名称変更、カテゴリ移動、減衰率変更）。

## アルゴリズム仕様

加重平均（Weighted Average）は以下のロジックで算出されます。

**定義:**

  * $N$: スコアの総数
  * $S_i$: $i$番目のスコア（$0 \le i < N$, $i=N-1$ が最新）
  * $r$: 減衰率（Decay Rate, $0 < r \le 1$）

**重み ($w_i$) の計算:**
最新のスコアを基準（$1.0$）とし、過去に遡るごとに $r$ を乗算します。
$$w_i = r^{(N-1)-i}$$

**加重平均 ($Avg$) の計算:**
$$Avg = \frac{\sum_{i=0}^{N-1} (S_i \times w_i)}{\sum_{i=0}^{N-1} w_i}$$

## ディレクトリ構成

ソースコードは次のように配置しています。

```text
src/
├── main.rs                 # 起動とウィンドウ設定
├── app.rs                  # 層の組み立て、Action の処理、画面状態の同期
├── domain/                 # データモデルと業務ルール
│   ├── mod.rs
│   ├── app_data.rs
│   ├── category.rs
│   ├── error.rs
│   ├── item.rs
│   ├── model.rs
│   ├── selection.rs
│   └── statistics.rs      # 減衰率付きの加重統計
├── application/            # ユースケース、入力解析、永続化ポート
│   ├── mod.rs
│   ├── error.rs
│   ├── input_parser.rs
│   ├── ports.rs
│   └── service.rs
├── infrastructure/
│   ├── mod.rs
│   └── json_store.rs       # JSON の保存と読み込み
└── ui/
    ├── mod.rs
    ├── action.rs           # 画面からの操作要求
    ├── fonts.rs
    ├── format.rs           # 数値の表示形式
    ├── ime.rs
    ├── state.rs
    ├── central_panel/
    │   ├── mod.rs         # パネルの組み立てと履歴選択
    │   ├── history.rs
    │   ├── score_input.rs
    │   └── chart/
    │       ├── mod.rs      # グラフの描画と操作
    │       ├── cache.rs    # 項目ごとの加重統計と Y 軸範囲のキャッシュ
    │       └── model.rs    # プロットデータ、Y 軸範囲、クリック判定
    ├── side_panel/
    │   ├── mod.rs
    │   ├── category_list.rs
    │   ├── filter.rs      # 検索、タグ絞り込み、並び替え
    │   └── item_row.rs    # 項目行とタグの表示
    └── modals/
        ├── mod.rs
        ├── add_category.rs
        ├── add_item.rs
        ├── confirm.rs
        ├── edit_category.rs
        ├── edit_item.rs
        ├── error.rs
        ├── item_form.rs
        └── tag_manager.rs
```

Linux から Windows 用実行ファイルを作成する `scripts/build-windows.sh` は、Cargo の成果物情報を読むために `jq` を使用します。Dev Container には `jq` が含まれます。

## ライセンス

[MIT License](https://www.google.com/search?q=LICENSE)

---

(超適当生成AI産)
