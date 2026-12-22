#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
cd "$ROOT_DIR"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

DRY_RUN=0
NO_PUSH=0
RUN_TESTS=0
ALLOW_BRANCH=0
COMMIT_MSG=""

usage() {
  cat <<'EOF'
使い方:
  ./ship.sh "コミットメッセージ"     # 自動フォーマット + lint + 全ステージング + commit + main へ push
  ./ship.sh                          # 対話式でコミットメッセージを入力して push

オプション:
  --test          push 前にローカルでも `cargo test --workspace` を実行する
  --no-push       lint・ステージング・commit まで行い push はしない
  --dry-run       lint と変更確認のみ実行（add / commit / push しない）
  --allow-branch  main 以外のブランチでも実行を許可する
  -h, --help      このヘルプを表示
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) DRY_RUN=1; shift ;;
    --no-push) NO_PUSH=1; shift ;;
    --test) RUN_TESTS=1; shift ;;
    --allow-branch) ALLOW_BRANCH=1; shift ;;
    -h|--help) usage; exit 0 ;;
    -*)
      echo "不明なオプションです: $1" >&2
      usage >&2
      exit 2
      ;;
    *)
      if [[ -z "$COMMIT_MSG" ]]; then
        COMMIT_MSG="$1"
      else
        COMMIT_MSG="$COMMIT_MSG $1"
      fi
      shift
      ;;
  esac
done

BRANCH="$(git branch --show-current)"
if [[ "$ALLOW_BRANCH" -eq 0 && "$BRANCH" != "main" ]]; then
  echo "エラー: 現在のブランチは '$BRANCH' です（main ブランチでの実行を想定しています）。" >&2
  echo "このまま続行したい場合は --allow-branch を付けてください。" >&2
  exit 1
fi

echo "✦ [1/5] Rust フォーマット (cargo fmt)..."
cargo fmt --all

echo "✦ [2/5] Rust Lint (cargo clippy -D warnings)..."
cargo clippy --workspace --all-targets -- -D warnings

echo "✦ [3/5] Shell / VS Code 拡張 / TypeScript Lint..."
bash -n start.sh
bash -n ship.sh
bash -n vscode-magie/install.sh
node --check vscode-magie/lspClient.js
node --check vscode-magie/extension.js
if [[ -d web/node_modules ]]; then
  npm --prefix web run typecheck
else
  echo "  (web/node_modules が未導入のため tsc をスキップ。CI で検証されます)"
fi

if [[ "$RUN_TESTS" -eq 1 ]]; then
  echo "✦ [追加] ローカルテスト実行 (cargo test --workspace)..."
  cargo test --workspace
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo ""
  echo "✦ --dry-run 完了: すべての lint を通過しました。"
  git status --short
  exit 0
fi

echo "✦ [4/5] 変更をすべてステージング (git add -A)..."
git add -A

if git diff --cached --quiet; then
  AHEAD="$(git rev-list --count "origin/$BRANCH..HEAD" 2>/dev/null || echo 0)"
  if [[ "$AHEAD" -gt 0 && "$NO_PUSH" -eq 0 ]]; then
    echo "✦ 新しい変更はありませんが未 push のコミットが ${AHEAD} 件あるため push します..."
    git push origin "$BRANCH"
    echo "✓ push 完了: https://github.com/GenMira/Magie/actions"
    exit 0
  fi
  echo "✦ コミットする変更がありません。"
  exit 0
fi

echo ""
git status --short
echo ""

if [[ -z "$COMMIT_MSG" ]]; then
  read -r -p "コミットメッセージを入力してください: " COMMIT_MSG
fi
if [[ -z "${COMMIT_MSG// }" ]]; then
  echo "エラー: コミットメッセージが空のため中止しました（ステージングは解除します）。" >&2
  git reset >/dev/null
  exit 1
fi

git commit -m "$COMMIT_MSG"

if [[ "$NO_PUSH" -eq 1 ]]; then
  echo "✓ ローカルコミット完了（--no-push のため push していません）"
  exit 0
fi

echo "✦ [5/5] origin/$BRANCH へ push 中..."
git push origin "$BRANCH"
echo ""
echo "✓ push 完了！GitHub Actions で CI ＆ Pages デプロイが自動実行されます:"
echo "  https://github.com/GenMira/Magie/actions"
