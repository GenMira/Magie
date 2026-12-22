# ✡ magie

**「1 平面 ＝ 1 型（`class` / `interface` / `enum`）」の純オブジェクト指向・魔法陣プログラミング言語 & IDE**

魔法陣の幾何構造でオブジェクト指向プログラムを設計・記述し、裏側で **純 C99** へコンパイルしてネイティブ実行（またはブラウザ内 WASM で契約検証＆魔力トレース実行）できるプログラミング言語です。

- **Web IDE（GitHub Pages）**: https://genmira.github.io/Magie/
- **言語仕様書**: [`docs/magie-syntax-spec.md`](docs/magie-syntax-spec.md)
- **サンプルコード集**: [`docs/magie-examples.md`](docs/magie-examples.md)

---

## 主な特徴

- **魔法陣 5 層 × 純 OOP の 1 対 1 対応**
  - **中央の主円**: クラス宣言・固有紋章・契約不変条件 (`invariant`)
  - **副円 / 副円の月**: メンバ変数 (`private` / `public`) ＆ ネスト構造体 (`struct`)
  - **六芒星（芒星）**: `package` / `import` / `extends` / `implements`（主円接線・頂点一致の厳密幾何）
  - **跨ぎ小円**: コンストラクタ (`new ClassName(...)`)
  - **最外円環**: メソッド群（Monaco Editor 一括記述・エラー行は赤枠仮ルーンで描画維持）
- **全体描画（Grand Deployment）**: `Main` を中心にプロジェクト内の全クラス・継承ツリーを対称多角形＋衛星展開した 1 枚の大魔法陣として可視化
- **実用的な v0.3 構文**: C# の書きやすさ × Go の明快さ（ポインタレスレシーバ `func (Student s)`、同一パッケージ内での別ファイルメソッド分割、`err` ＋ `?` エラー伝搬、共変代入、`interface` / `enum`、`List<T>` / `Queue<T>` / `Stack<T>`、`$"..."` 文字列補間、`for i, x in list`、自動 `break` の `switch`、`@cache` / `@override` / `@bench` / `@trace`）
- **実行・再編集できる魔法陣 SVG**: Web IDE・CLI から出力する SVG の `<metadata id="magie-payload">` にプログラム構造を封印。画像として閲覧できるまま、Web IDE へアップロード／ドラッグ＆ドロップでプロジェクト全体または単体クラスを復元可能
- **1 つの Rust コアで全環境に対応**: `magie-core` から Web IDE（WASM）、統合 CLI (`magie`)、ローカル完結の LSP (`magie lsp`) ＋ VS Code 拡張を駆動

---

## 構文イメージ

```go
package school

@override
public func (Student s) introduce() string {
    var rank = s.grade == 4 ? "Senior" : "Junior"
    return $"Student: {s.name} ({s.affiliation}, Grade {s.grade} / {rank})"
}

public func (Student s) promote(int nextGrade, string nextDept) err {
    s.updateGrade(nextGrade)?
    s.affiliation = nextDept
    return nil
}

@cache
@bench
public func fib(int n) int => n <= 1 ? n : fib(n - 1) + fib(n - 2)
```

---

## クイックスタート

### 1. Web IDE をローカル起動する

Rust（`wasm32-unknown-unknown`）・`wasm-pack`・Node.js が入っていれば 1 コマンドで起動します（ローカル `clang` ブリッジ `magie-runner` と Vite 開発サーバーを同時起動）。

```sh
./start.sh
```

ブラウザで `http://127.0.0.1:5174/` を開いて利用できます（`Ctrl+C` で両方停止）。

### 2. CLI (`magie`) を使う

```sh
cargo build --release -p magie-cli

./target/release/magie new /tmp/magie-demo
./target/release/magie check /tmp/magie-demo
./target/release/magie run /tmp/magie-demo          # C99 → clang でネイティブ実行
./target/release/magie run /tmp/magie-demo --interp # 契約検証付き Rust インタプリタ実行
./target/release/magie build /tmp/magie-demo -o /tmp/demo_bin
./target/release/magie svg /tmp/magie-demo --deploy -o /tmp/demo.svg
```

### 3. VS Code 拡張（＋ローカル LSP）を入れる

外部サーバー・追加 npm インストール不要で、シンタックスハイライト・赤波線・補完・別ファイル定義ジャンプ・保存前リアルタイム魔法陣プレビューが使えます。

```sh
./vscode-magie/install.sh
```

実行後に VS Code を再読み込みし、`.magie` ファイルを開いてエディタ右上のプレビューボタンから魔法陣を表示できます。詳細は [`vscode-magie/README.md`](vscode-magie/README.md) を参照してください。

---

## ディレクトリ構成

| パス | 役割 |
|---|---|
| `crates/magie-core` | 言語コア（IR・パーサ・型/可視性チェッカ・C99 生成・契約インタプリタ・幾何レイアウト・SVG レンダラ） |
| `crates/magie-wasm` | Web IDE 用 WASM ブリッジ (`wasm-bindgen`) |
| `crates/magie-cli` | 統合 CLI (`magie`) ＆ ローカル LSP サーバー (`magie lsp`) |
| `crates/magie-runner` | ローカル C99 / Clang 実行用 HTTP ブリッジ (`127.0.0.1:3842`) |
| `web/` | Web IDE フロントエンド（React + TypeScript + Monaco Editor + SVG、`web/src/i18n/ja.ts` に UI 文言集約） |
| `vscode-magie/` | VS Code 拡張機能（TextMate 文法・stdio LSP クライアント・Webview ライブ魔法陣プレビュー） |
| `docs/` | 言語仕様書・サンプルコード集 |
| `.github/workflows/` | GitHub Pages 自動ビルド＆デプロイ設定 |
| `archived/` | 初期プロトタイプ（v1）および開発途中の退避スナップショット |

---

## テスト

```sh
cargo test --workspace
node vscode-magie/test/smoke.mjs
npm --prefix web run build
```
