#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
V2_DIR="$ROOT_DIR/v2"
WEB_DIR="$V2_DIR/web"
RUNNER_BIN="$V2_DIR/target/debug/magie-runner"

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

# 初回・未ビルド時の自動セットアップ
if [ ! -x "$RUNNER_BIN" ]; then
  echo "✦ magie-runner をビルド中..."
  (cd "$V2_DIR" && cargo build -p magie-runner)
fi

if [ ! -f "$WEB_DIR/src/wasm-pkg/magie_wasm.js" ]; then
  echo "✦ magie-wasm をビルド中..."
  wasm-pack build "$V2_DIR/crates/magie-wasm" --target web --out-dir "$WEB_DIR/src/wasm-pkg" --no-opt
fi

if [ ! -d "$WEB_DIR/node_modules" ]; then
  echo "✦ Web 依存パッケージをインストール中..."
  npm --prefix "$WEB_DIR" install
fi

RUNNER_PID=""
cleanup() {
  echo ""
  echo "✦ magie サーバーを停止中..."
  if [ -n "$RUNNER_PID" ] && kill -0 "$RUNNER_PID" 2>/dev/null; then
    kill "$RUNNER_PID" 2>/dev/null || true
    wait "$RUNNER_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT INT TERM

echo "✦ magie-runner (C99 bridge) を起動中..."
"$RUNNER_BIN" &
RUNNER_PID=$!

echo "✦ magie IDE を起動中: http://127.0.0.1:5174/  (Ctrl+C で両方停止)"
cd "$WEB_DIR"
npm run dev -- --host 127.0.0.1 --port 5174
