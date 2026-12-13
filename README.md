# Astral Circle — 魔法陣プログラミング環境

天体図・アストロラーベ型の魔法陣をGUI上で直接構築し、C99（＋オブジェクト指向クラス構文）と相互変換・実行できるビジュアルプログラミング環境です。

## アーキテクチャ

* **コア (`crates/magic-core`)**：純 Rust 実装（Bigraph IR：`place graph` + `link graph`、C/OOP双方向パーサ・生成器、天体図極座標レイアウト、抽象描画コマンド `Scene`、ステップトレース付き軽量インタプリタ）。
* **WASM (`crates/magic-wasm`)**：`magic-core` をブラウザ内で 0ms 動作させる薄い `wasm-bindgen` ラッパー。
* **ローカルC実行ブリッジ (`crates/magic-runner`)**：任意起動の極小ローカルサーバー（`clang`/`gcc` で本物のC99ネイティブコンパイル＆実行）。
* **Webエディタ (`web/`)**：TypeScript (React) + Vite + 抽象SVGレンダラー（将来 Canvas / WebGPU / Tauri ネイティブ描画へ差し替え可能）。
* **差し替え自在なグリフパック (`web/public/glyphs/`)**：英字26文字ルーン・数字・大型演算子シンボル・装飾クレストを外部 JSON + SVG ファイルで管理。Rust再ビルドなしで差し替え可能。

## 起動方法

### 1. Webエディタ起動（サーバー不要・WASM完結モード）
```bash
cd web
npm install
npm run wasm   # crates/magic-wasm をビルド（初回・Rust変更時）
npm run dev    # http://localhost:5173 で起動
```

### 2. 本物の `clang` でネイティブ実行したい場合（任意）
別ターミナルでローカル実行ブリッジを起動し、画面右上の実行エンジンを `Local Clang` に切り替えます：
```bash
cargo run -p magic-runner
```

## ルーン文字・数字・演算子SVGの差し替え
詳細は [`web/public/glyphs/HOW_TO_CUSTOMIZE.md`](web/public/glyphs/HOW_TO_CUSTOMIZE.md) を参照してください。
エディタ右上の **「ᚱ グリフ / SVG差替」** からも `.svg` をドロップして即座に差し替え＆ `glyph-pack.json` 書き出しができます。
