# グリフパック（文字・数字・演算子SVG）の差し替えガイド

このフォルダ（`web/public/glyphs/`）のファイルを編集するだけで、**Rustコアを再ビルドすることなく**魔法陣のルーン文字・数字・演算子シンボル・装飾クレストを自由に差し替えられます。

## 差し替え方法（2通り）

### 方法1：ファイルで差し替える（永続化）
1. 自作の `.svg` ファイルを `web/public/glyphs/svg/` に置きます（例：`web/public/glyphs/svg/my-plus.svg`）。
   * 線画の色を `stroke="currentColor"`（または `fill="currentColor"`）にしておくと、魔力発光アニメーションの色にも自動追従します。
2. `web/public/glyphs/glyph-pack.json` の対応するキー（例：`"op.add"` や `"digit.7"` や `"rune.a"`）の `svgFile` を書き換えます：
   ```json
   "op.add": {
     "plain": "+",
     "name": "自作の加算紋章",
     "svgFile": "/glyphs/svg/my-plus.svg",
     "scale": 1.65
   }
   ```
3. ブラウザをリロードすると即座に反映されます。

### 方法2：エディタUIからライブ差し替えして試す
* エディタ上部の **「グリフ辞典 / SVG差し替え」** ボタンを開き、変えたい文字・数字・演算子のカードに `.svg` ファイルをドロップ（またはファイル選択）すると即座に魔法陣へ反映されます。
* 気に入ったら「`glyph-pack.json` を書き出し」で保存できます。

## 主なキー一覧
* 英字26文字：`rune.a` 〜 `rune.z`
* 数字：`digit.0` 〜 `digit.9`
* 演算子：`op.add` (`+`), `op.sub` (`-`), `op.mul` (`*`), `op.div` (`/`), `op.mod` (`%`), `op.assign` (`=`), `op.eq` (`==`), `op.neq` (`!=`), `op.lt` (`<`), `op.lte` (`<=`), `op.gt` (`>`), `op.gte` (`>=`), `op.and` (`&&`), `op.or` (`||`), `op.not` (`!`), `op.dot` (`.`)
* 制御・型：`kw.if`, `kw.while`, `kw.for`, `kw.return`, `type.int`, `type.double`, `type.char`, `type.void`
* 装飾クレスト：`ornament.crest_top`, `ornament.crest_bottom`
