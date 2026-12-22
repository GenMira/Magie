#!/usr/bin/env bash
set -euo pipefail

if (( $# > 1 )) || [[ $# == 1 && $1 != --rebuild ]]; then
    printf '使い方: %s [--rebuild]\n' "$0" >&2
    exit 2
fi

extension_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
repo_root="$(cd -- "$extension_dir/../.." && pwd -P)"
binary="$repo_root/v2/target/release/magie"
cargo_link="$HOME/.cargo/bin/magie"
vscode_link="$HOME/.vscode/extensions/magie-lang"

for destination in "$cargo_link" "$vscode_link"; do
    if [[ -e "$destination" && ! -L "$destination" ]]; then
        printf '既存のファイルまたはディレクトリを移動してから再実行してください: %s\n' "$destination" >&2
        exit 1
    fi
done

if [[ ! -x "$binary" || "${1:-}" == --rebuild ]]; then
    (cd -- "$repo_root/v2" && cargo build --release --offline -p magie-cli)
fi
if [[ ! -x "$binary" ]]; then
    printf 'magie 実行ファイルが見つかりません: %s\n' "$binary" >&2
    exit 1
fi

mkdir -p -- "$(dirname -- "$cargo_link")" "$(dirname -- "$vscode_link")"
ln -sfn -- "$binary" "$cargo_link"
ln -sfn -- "$extension_dir" "$vscode_link"

printf 'magie CLI と VS Code 拡張機能をインストールしました。\n'
printf 'VS Code を再読み込みすると \x60.magie\x60 が有効になります。\n'
