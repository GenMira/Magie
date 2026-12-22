# magie 言語仕様書 (v0.3 改訂版)

`magie` は **「1平面 ＝ 1型（`class` / `interface` / `enum`）」の純オブジェクト指向・魔法陣プログラミング言語** です。
C# の書きやすさと Go の明快なメソッド／エラー記法を融合し、裏側では **純 C99 コードへトランスパイル** してネイティブ実行（および WASM 契約検証実行）を行います。

---

## 1. 設計ポリシー

1. **ポインタを意識させない純 OOP**
   - ユーザーコードに `*` や `&` は書かない。基底クラス型・`interface` 型への共変代入（ポリモーフィズム）やジェネリックコレクションのメモリ管理はすべてコンパイラが C99 側で自動生成する。
2. **「構造はフォーム、ロジックは Monaco Editor」のハイブリッド**
   - クラス／インターフェース／列挙型のメタ宣言・不変条件・メンバ変数・月構造体・import/継承・コンストラクタは魔法陣ゾーン＋フォーム UI で編集。
   - **メソッド定義群（最外円環）は 1 つの Monaco Editor で一括記述**する。
3. **例外 (`try / catch`) なし ＋ `err` 値返却 ＋ `?` エラー伝搬**
   - 失敗しうる操作は `err` を返し、呼び出し側は `if e != nil` で処理するか、`?` 演算子で簡潔に上位へ伝搬する。
4. **メソッドチェーン推奨（パイプ演算子 `|>` は非採用）**
   - OOP の一貫性を保つため、処理の連鎖は `obj.step1().step2()` のメソッドチェーンで記述する。

---

## 2. 魔法陣平面の種類と 5 層対応

1 つの型が 1 つの魔法陣平面に対応する。`.magie` テキストファイルと型平面の対応は §10 を参照。

| 平面の種類 | 魔法陣の見た目 | 役割 |
|---|---|---|
| **`class`** | 実線コア＋5層構造 | 通常のクラス（状態＋振る舞い＋契約） |
| **`interface`** | 破線・中空コア＋最外円環にシグネチャのみ | 実装を持たない契約型（メソッドシグネチャ定義） |
| **`enum`** | 主円＋副円に列挙子リスト | 名前付き定数の列挙型（`switch` で網羅分岐可能） |

### `class` 平面の 5 層マッピング

| 魔法陣の層 | 役割 | 編集方法 |
|---|---|---|
| **中央の主円** | クラス宣言・固有紋章・不変条件 (`invariant`) | フォーム UI |
| **副円（中間円環）** | メンバ変数定義（`public` / `private`） | フォーム UI |
| **副円の月** | クラス内ネスト構造体 (`struct`) / 補助 `enum` | フォーム UI |
| **六芒星（芒星）** | `package` / `import` / `extends` / `implements` | フォーム UI |
| **跨ぎ小円** | コンストラクタ (`new ClassName(...)`) | フォーム UI |
| **最外円環** | **メソッド定義群** | **Monaco Editor（全メソッド一括記述）** |

---

## 3. メソッド定義構文（Monaco Editor）

### 3.1 インスタンスメソッド（ポインタレスレシーバ）

```text
[@アノテーション]
<可視性> func (<クラス名> <レシーバ名>) <メソッド名>(<引数リスト>) [<戻り値型>] {
    <処理...>
}
```

- **可視性**: `public` / `private`（省略時は `public`）
- **レシーバ**は引数宣言と同じく型を先に書き、`(<クラス名> <レシーバ名>)` とする。`)` とメソッド名の間の空白は省略できる。ポインタ記号 `*` は不要で、読み取りもフィールド書き換えもそのまま記述できる（例：`s.grade = nextGrade`）。
- **戻り値型**:
  - 戻り値なし（`void`）は省略可（`void` と書いても可）。
  - 単一戻り値: `) int`, `) string`, `) Position`, `) err`
  - 多値戻り値: `) (int, err)`, `) (Position, err)`

### 3.2 式本体メソッド（C# 風 `=>`）

1 式を返すだけのメソッドは `{ return ... }` を省略できる。

```text
public func (Student s) getName() string => s.name
public func (Position p) equals(Position opp) bool => p.row == opp.row && p.column == opp.column
```

### 3.3 静的メソッド（`static` 省略可）

**レシーバ `(...)` が無ければ自動的に静的メソッド** となる（`static` を明記しても省略しても可）。

```text
public func main() int {
    ...
    return 0
}

public func format() {
    println("error FORMAT")
}
```

### 3.4 `interface` のメソッド宣言

`interface` 平面の最外円環には、レシーバと本体を省略したシグネチャのみを記述する。

```text
public func solve(Position minotaur, Position player) Position
```

---

## 4. 型システム・ポリモーフィズム・`enum`・標準コレクション

### 4.1 組み込み型

| magie の型 | C99 変換先 | 備考 |
|---|---|---|
| `int` | `int` | 符号付き整数 |
| `double` | `double` | 倍精度浮動小数 |
| `bool` | `int` (`0` / `1`) | `true` / `false` |
| `string` | `const char*` | 文字列リテラル・文字列補間 `$"..."` 対応 |
| `err` | `magie_err` (`const char*`, `NULL` = 正常) | `nil`（正常） / `err("理由")` |
| `enum` | `typedef enum { ... } Name;` | `Direction.North` 形式で参照 |
| `class` / `struct` | 構造体（必要時 vtable 付きラッパー） | 継承・多態性対応 |
| `interface` | `{ void* data; const VTable* vtbl; }` | 動的ディスパッチ対応 |

### 4.2 ポリモーフィズム（共変代入）

基底クラス型や `interface` 型の変数・フィールド・引数・コレクション要素に、派生クラス／実装クラスのインスタンスをそのまま代入できる。

```text
// 基底クラス型への代入
People tarou = new Student("Tarou", 2, "CS")

// interface 型への代入
Solver solver = new EuclideanSolver(5, 9)
var next = solver.solve(mPos, pPos)

// コレクションにも混在格納可能
var members = new List<People>()
members.add(new Student("Miram", 3, "CS"))
members.add(new Teacher("Prof. A", "Algorithms"))
```

### 4.3 `enum`（列挙型）

```text
// Direction.magie (enum 平面) またはクラス内定義
enum Direction {
    North,
    East,
    South,
    West
}
```

参照は `Direction.North` のようにドット記法で行う。

### 4.4 標準ジェネリックコレクション（Python 風の標準サポート）

`import` なしで全クラスから標準利用できる。C99 生成時は使用された型 `T` ごとに単相化（`magie_List_Position` 等）して高速な動的配列／リングバッファを展開する。

#### `List<T>`（可変長リスト）
- 生成: `new List<T>()` またはリテラル `List<int> [1, 2, 3]` / `var nums = [1, 2, 3]`
- 操作:
  - `list.add(x)` — 末尾追加
  - `list[i]` / `list.get(i)` — 要素取得（負インデックス `-1` で末尾取得も可）
  - `list[i] = x` / `list.set(i, x)` — 要素更新
  - `list.pop()` — 末尾要素を取り出して返す `(T, err)`
  - `list.len()` — 要素数 (`int`)
  - `list.isEmpty()` — 空判定 (`bool`)
  - `list.reverse()` — 反転
  - `list.contains(x)` — 包含判定 (`bool`)

#### `Queue<T>`（FIFO キュー・BFS 等に最適）
- 生成: `new Queue<T>()`
- 操作:
  - `q.push(x)` — 末尾へ追加（enqueue）
  - `q.pop()` — 先頭から取り出し `(T, err)`（dequeue）
  - `q.peek()` — 先頭を参照 `(T, err)`
  - `q.len()` / `q.isEmpty()`

#### `Stack<T>`（LIFO スタック・DFS 等に最適）
- 生成: `new Stack<T>()`
- 操作:
  - `st.push(x)` — 積む
  - `st.pop()` — 先頭から取り出し `(T, err)`
  - `st.peek()` — 先頭を参照 `(T, err)`
  - `st.len()` / `st.isEmpty()`

### 4.5 変数宣言・型推論・セミコロン

- 明示型: `int count = 0` / `People tarou = new Student(...)`
- 型推論: `var count = 0` / `var q = new Queue<Position>()`
- 複数同時宣言・代入: `int a, b, c = 1, 2, 3` / `var val, e = calc.divide(10, 2)`
- セミコロンは原則不要（改行区切り）。

---

## 5. エラー処理（`err` ＋ エラー伝搬演算子 `?`）

`try / catch / throw` は持たず、`err` 値で明示的に扱う。

### 5.1 基本のエラー返却と判定

```text
public func (Calculator c) divide(int a, int b) (int, err) {
    if b == 0 {
        return 0, err("zero division")
    }
    return a / b, nil
}
```

### 5.2 エラー伝搬演算子 `?`

戻り値の末尾が `err` のメソッド内では、式の末尾に **`?`** を付けることで「`err != nil` なら即座に呼び出し元へその `err` を返し、`nil` なら値を取り出す」ことができる。

```text
public func (Ritual r) compute(int x, int y) (int, err) {
    var q = r.calc.divide(x, y)?    // エラーなら即 return 0, e
    r.student.updateGrade(q)?       // 戻り値 err のみの関数でも利用可能
    return q * 2, nil
}
```

- 自分でエラーを処理したい場所では従来通り `var q, e = r.calc.divide(x, y)` と `if e != nil { ... }` を書ける。
- 正常終了（`err == nil`）のときのみ主円の `invariant` を検証し、`err != nil` で拒否返却した場合は契約違反クラッシュにせず呼び出し元へ `err` を返す。

---

## 6. 式・演算子・文字列補間

### 6.1 文字列補間（C# 風 `$"..."`）

```text
println($"Name={s.name}, Grade={s.grade}")
var msg = $"step {step}: ({p.row}, {p.column})"
```

- `{式}` の型に応じて C99 の `printf` / `snprintf` フォーマットへ自動展開する。
- 波括弧自体は `{{` / `}}` でエスケープ。

### 6.2 三項演算子（`条件 ? 真の式 : 偽の式`）

```text
c.hp = c.hp >= amount ? c.hp - amount : 0
var rank = s.grade == 4 ? "Senior" : s.grade >= 2 ? "Upper" : "Freshman"
```

- 右結合。パーサは `?` の後ろに式と `:` が続けば三項演算子、文末／`.`／`)` 等ならエラー伝搬演算子 `?` として曖昧さなく判別する。

---

## 7. 制御構文（すべて括弧 `()` なし！）

`if` / `while` / `for` / `switch` の条件式には **外側の丸括弧 `()` を書かない**（式中の演算優先順位としての `(a + b) * c` は通常通り使用可能）。

### 7.1 `if / else if / else`

```text
if s.grade == 4 {
    println("Senior")
} else if s.grade >= 2 {
    println("Upper")
} else {
    println("Freshman")
}
```

### 7.2 `for` ループ（範囲・要素・`enumerate` 風・Go 風条件ループ統一）

```text
// 1. 範囲ループ（0 <= i < n / 1 <= i <= n）
for i in 0..5 {
    println($"i = {i}")
}
for i in 1..=15 {
    ...
}

// 2. コレクション走査（要素のみ）
for pos in route {
    println($"({pos.row}, {pos.column})")
}

// 3. インデックス＋要素（Python enumerate / Go range 風！）
for i, pos in route {
    println($"step {i}: ({pos.row}, {pos.column})")
}

// 4. Go 風条件ループ（while の代わりにも使える）
for !player.isOnGoal() && !isCaught {
    ...
}
```

※ `while !done { ... }` も `for !done { ... }` のエイリアスとして利用可能。`break` / `continue` 対応。

### 7.3 `switch` 文（自動 `break`・`int` / `enum` / `string` 対応）

各 `case` の末尾で **自動的に抜ける（fallthrough しない）** ため、`break` の書き忘れバグが起きない。

```text
switch strategy {
case "CROW EUCLIDEAN":
    m.solver = new EuclideanSolver(rows, cols)
case "CROW MANHATTAN":
    m.solver = new ManhattanSolver(rows, cols)
case "MAZE STEPS":
    m.solver = new MazeStepsSolver(rows, cols)
default:
    return err($"unknown strategy: {strategy}")
}
```

`enum` との組み合わせ：

```text
switch dir {
case Direction.North:
    return new Position(p.row - 1, p.column)
case Direction.East:
    return new Position(p.row, p.column + 1)
case Direction.South:
    return new Position(p.row + 1, p.column)
case Direction.West:
    return new Position(p.row, p.column - 1)
}
```

---

## 8. アノテーション（v0.3 採用の 4 種類）

メソッド宣言の直前に `@名前` で付与する。

| アノテーション | 動作 |
|---|---|
| **`@cache`** | 引数→戻り値のメモ化キャッシュテーブルを C99 / WASM 側に自動生成し、同一引数の再計算を省略する（Python の `@lru_cache` 相当） |
| **`@override`** | 親クラスまたは実装先 `interface` に同名・互換シグネチャのメソッドが存在することを静的検証する |
| **`@bench`** | メソッドの実行時間のみを自動計測し、終了時に `[bench] Class.method(): 0.12 ms` 形式でコンソール出力する |
| **`@trace`** | メソッドの呼び出し時（引数）と終了時（戻り値／`err`）を自動でトレースログ出力する |

複数アノテーションの重ね付けも可能：

```text
@cache
@bench
public func fib(int n) int =>
    n <= 1 ? n : fib(n - 1) + fib(n - 2)
```

---

## 9. Monaco Editor × 魔法陣のリアルタイム連動仕様

1. **全メソッド一括編集**:
   - 右パネルの「外環（メソッド）」タブに **Monaco Editor** を搭載し、選択中クラスの全メソッドを 1 バッファで編集する（魔法陣と右パネルの境界線はドラッグで幅調整可能）。
2. **エラー行の仮ルーン描画**:
   - 入力途中の構文エラーでも魔法陣全体は消さず、正常な行は AST からルーン刻印、**エラー行だけ生文字をルーン変換して仮描画＋赤枠表示**（Monaco 側にも赤波線表示）する。
3. **双方向カーソル連動**:
   - エディタのカーソル行 → 魔法陣の最外円環で対応する文が金色ハイライト。
   - 魔法陣の文・大区切り `❖` をクリック → Monaco の該当メソッド・行へジャンプ。

---

## 10. `.magie` テキストファイルと CLI

### 10.1 ファイル全体の構文

`.magie` ファイルには `package`、`import`、型宣言、トップレベルの関数を書ける。`package` の省略時は `app` になる。`import People` や `import school.People` は magie の型を、`import <stdio.h>` は C ヘッダーを指定する。

```magie
package school
import <stdio.h>

interface Speaker {
    public func introduce() string
}

enum Year { First, Second, Third, Fourth }

class People {
    public string name
    public func (People p) introduce() string => p.name
}

class Student extends People implements Speaker {
    private int grade = 1
    invariant grade >= 1 && grade <= 4 : "Grade must be between 1 and 4"

    struct Profile {
        string affiliation = "Undeclared"
        Year year = Year.First
    }

    private Profile profile

    new Student(string name, int grade) {
        this.name = name
        this.grade = grade
    }

    private func (Student s) yearNumber() int {
        return s.grade
    }
}
```

- クラスは `extends` で親クラスを一つ、`implements` でインターフェースをカンマ区切りで指定できる。インターフェースの宣言にはレシーバや本体を付けず、列挙子はカンマで区切る。
- フィールドと `struct` のメンバーは `型 名前` の順で宣言し、`= 式` で初期値を指定できる。`invariant 条件式` の後ろには任意で `: "失敗時のメッセージ"` を付けられる。
- コンストラクタは `new クラス名(引数) { ... }` と書く。本体では `this` で初期化中のオブジェクトを参照し、呼び出し側では `new Student("Tarou", 2)` のように生成する。
- インスタンスメソッドは `func (型 レシーバ名) 名前(引数) 戻り値型`、静的メソッドとトップレベルの関数はレシーバを省いた形を使う。本体にはブロックまたは `=> 式` が使える。戻り値型、複数戻り値、アノテーションは §3 と §8 を参照。

### 10.2 パッケージと外部メソッド

同じパッケージに複数の型を宣言できる。一つのファイルにまとめても、複数のファイルに分けてもよい。上のクラス宣言と同じ `package school` を指定して、たとえば `StudentActions.magie` に次のように書くと、ローダーがメソッドを `Student` に追加する。

```magie
package school

@override
public func (Student s) introduce() string =>
    $"Student: {s.name} (grade {s.grade})"

public func (Student s) updateGrade(int nextGrade) err {
    if nextGrade < 1 || nextGrade > 4 {
        return err("Grade must be between 1 and 4")
    }
    s.grade = nextGrade
    return nil
}
```

外部メソッドのレシーバには同じパッケージ内の既存クラスを指定する。クラス本体と外部ファイルを通して、同じクラスに同名のメソッドを重複宣言するとエラーになる。実行の入口は、たとえば `Main.magie` のトップレベルに定義する。

```magie
package school

public func main() int {
    People tarou = new Student("Tarou", 2)
    println(tarou.introduce())
    return 0
}
```

### 10.3 クラス境界と可視性

フィールドは既定で `private`、メソッドは既定で `public`。宣言に `public` を付けると、他クラスのコードからフィールドを読み書きしたり、メソッドを呼び出したりできる。 `private` メンバーへのアクセスは宣言元クラスのコードに限られ、同じパッケージの別クラスや派生クラスからのアクセスもエラーになる。`Student` の外部メソッドは `Student` の一部として扱うため、別ファイルにあっても `s.grade` にアクセスできる。

### 10.4 CLI

`<path>` には単一の `.magie` ファイル、またはプロジェクトのディレクトリを渡す。ディレクトリ指定では配下の `.magie` ファイルを再帰的に読み込むため、ファイルを分割したプロジェクトにはディレクトリを指定する。

| コマンド | 動作 |
|---|---|
| `magie run <path> [--interp]` | 検査後に C99 を Clang（利用できなければ GCC）でコンパイルして実行する。`--interp` なら Rust インタープリターで実行する。`magie <file.magie> [--interp]` も利用できる。 |
| `magie build <path> [-o <output>] [--emit-c]` | 既定ではカレントディレクトリに入口クラス名を小文字にした名前でネイティブ実行ファイルを生成する。`--emit-c` は C99 ソースを生成し、`-o` の省略時は `<project_name>.c`、`-o -` なら標準出力に書く。 |
| `magie check <path>` | 読み込みと静的検査の診断を表示する。エラーがあれば終了コードは 1 になる。 |
| `magie svg <path> [--class <ClassName> \| --deploy] [-o <out.svg>] [--light] [--glyphs <pack.json>]` | 型が一つならその型の魔法陣を、複数なら展開魔法陣を SVG に出力する。`--class` で型を選び、`--deploy` で展開魔法陣を指定する。既定の出力名はそれぞれ `<ClassName>.svg` と `<project_name>_deployment.svg`。`--light` は明色テーマを選び、`--glyphs` は埋め込みグリフパックを指定の JSON に差し替える。描画できる型があれば、メソッドの構文エラーは赤い円弧で表示される。 |
| `magie new <dir>` | 新規または空のディレクトリに `People.magie`、`Student.magie`、`StudentActions.magie`、`Main.magie` を作成する。 |

`magie --help`（`-h`）でヘルプ、`magie --version`（`-V`）でバージョンを表示する。
