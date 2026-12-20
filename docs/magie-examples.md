# magie 構文サンプルコード集 (v0.3 改訂版)

[magie-syntax-spec.md](./magie-syntax-spec.md)（v0.3 改訂版）の全機能（共変代入、`interface`、`enum`、括弧なし制御構文、`for i, x in list`、`switch`、`List<T>` / `Queue<T>` / `Stack<T>`、エラー伝搬 `?`、`@cache` / `@override` / `@bench` / `@trace`）を使ったサンプルコード集です。

（※各平面の主円・副円・六芒星・コンストラクタはフォーム UI で定義する前提とし、コードブロック本体に **Monaco Editor で記述するメソッド部** を記載しています）

---

## 例 1：ポリモーフィズム（`People tarou = new Student(...)`）＋ `?` エラー伝搬

### `school/People.magie`（基底クラス）
- **主円**: `class People`
- **副円**: `public string name`
- **小円**: `new People(string name)`

```go
public func (People p) getName() string => p.name

public func (People p) introduce() string =>
    $"Person: {p.name}"
```

### `school/Student.magie`（`People` を継承）
- **主円**: `class Student` / `invariant: grade >= 1 && grade <= 4`
- **六芒星**: `package school`, `import school.People`, `extends People`
- **副円**: `private int grade = 1`, `private string affiliation`
- **小円**: `new Student(string name, int grade, string affiliation)`

```go
public func (Student s) getGrade() int => s.grade
public func (Student s) getAffiliation() string => s.affiliation

@override
public func (Student s) introduce() string {
    var rank = s.grade == 4 ? "Senior" : s.grade >= 2 ? "Upper" : "Freshman"
    return $"Student: {s.name} ({s.affiliation}, Grade {s.grade} / {rank})"
}

@trace
public func (Student s) updateGrade(int nextGrade) err {
    if nextGrade < 1 || nextGrade > 4 {
        return err($"不正な学年: {nextGrade}")
    }
    s.grade = nextGrade
    return nil
}

public func (Student s) promoteAndTransfer(int nextGrade, string nextDept) err {
    // `?` でエラーを即座に呼び出し元へ伝搬！
    s.updateGrade(nextGrade)?
    if nextDept == "" {
        return err("所属学部が空です")
    }
    s.affiliation = nextDept
    return nil
}
```

### `school/Main.magie`（`static` 省略・共変代入・`for i, p in members`）

```go
public func main() int {
    // 共変代入: 基底クラス型 People の変数や List<People> に Student を格納
    People tarou = new Student("Tarou", 2, "Computer Science")
    var miram = new Student("Miram", 3, "Arcane Informatics")

    var e = miram.promoteAndTransfer(4, "Magick Engineering")
    if e != nil {
        println($"更新エラー: {e}")
        return 1
    }

    var members = new List<People>()
    members.add(tarou)
    members.add(miram)

    // Python の enumerate / Go の range 風ループ
    for i, person in members {
        println($"[{i}] {person.introduce()}")
    }
    return 0
}
```

---

## 例 2：OOP-2026-5 ミノタウロス迷宮（`interface Solver`・`enum Direction`・`Queue<T>` 本格 BFS 版！）

`interface`・`enum`・`switch`・`List<T>`・`Queue<T>`・`?` が揃ったことで、元の Java 課題 `OOP-2026-5` の **本物のポリモーフィズムと BFS** がそのまま綺麗に書けます！

### `lib/Direction.magie`（`enum` 平面）

```go
enum Direction {
    North,
    East,
    South,
    West
}
```

### `lib/Position.magie`
- **主円**: `class Position` / `invariant: row >= 0 && column >= 0`
- **副円**: `public int row`, `public int column`

```go
public func (Position p) equals(Position opp) bool =>
    p.row == opp.row && p.column == opp.column

public func (Position p) distance(Position opp) int {
    var dr = p.row - opp.row
    var dc = p.column - opp.column
    return dr * dr + dc * dc
}

public func (Position p) manhattan(Position opp) int {
    var dr = p.row - opp.row
    var dc = p.column - opp.column
    return (dr < 0 ? -dr : dr) + (dc < 0 ? -dc : dc)
}

public func (Position p) step(Direction dir) Position {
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
}

public func (Position p) neighbors() List<Position> {
    var list = new List<Position>()
    list.add(p.step(Direction.North))
    list.add(p.step(Direction.East))
    list.add(p.step(Direction.South))
    list.add(p.step(Direction.West))
    return list
}
```

### `solver/Solver.magie`（`interface` 平面！）
- **主円**: `interface Solver`（破線コア）
- **六芒星**: `package solver`, `import lib.Position`

```go
public func solve(Position minotaur, Position player) Position
```

### `solver/EuclideanSolver.magie`（`implements Solver`）
- **六芒星**: `package solver`, `import solver.Solver`, `import lib.Position`, `implements Solver`
- **副円**: `private int rows`, `private int cols`

```go
@override
@bench
public func (EuclideanSolver ev) solve(Position minotaur, Position player) Position {
    var best = minotaur
    var bestDist = -1

    for next in minotaur.neighbors() {
        if !ev.isPassable(next.row, next.column) {
            continue
        }
        var d = next.distance(player)
        if bestDist == -1 || d < bestDist {
            bestDist = d
            best = next
        }
    }
    return best
}

private func (EuclideanSolver ev) isPassable(int r, int c) bool {
    if r < 0 || r >= ev.rows || c < 0 || c >= ev.cols {
        return false
    }
    if r == 1 && c >= 1 && c <= 6 {
        return true
    }
    if r == 2 && c == 3 {
        return true
    }
    return r == 3 && c >= 1 && c <= 6
}
```

### `game/Minotaur.magie`（`interface` 型フィールド＋`switch` で戦略切替！）
- **六芒星**: `package game`, `import solver.Solver`, `import solver.EuclideanSolver`, `import solver.ManhattanSolver`, `import solver.MazeStepsSolver`, `import lib.Position`
- **副円**: `private Solver solver`, `private Position pos`

```go
public func (Minotaur m) selectStrategy(string strategy, int rows, int cols) err {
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
    return nil
}

public func (Minotaur m) move(Position playerPos) {
    m.pos = m.solver.solve(m.pos, playerPos)
}

public func (Minotaur m) getPosition() Position => m.pos
```

### `game/PathFinder.magie`（`Queue<Position>` ＆ `Stack<Position>` を使った BFS 経路復元）

```go
@bench
public func (PathFinder pf) findShortestRoute(Position start, Position goal) (List<Position>, err) {
    var que = new Queue<Position>()
    var visited = new List<Position>()
    que.push(start)
    visited.add(start)

    for !que.isEmpty() {
        var cur = que.pop()?
        if cur.equals(goal) {
            return pf.reconstructPath(start, goal)
        }
        for next in cur.neighbors() {
            if pf.canEnter(next) && !visited.contains(next) {
                visited.add(next)
                que.push(next)
            }
        }
    }
    return new List<Position>(), err("NO_ROUTE")
}

// Stack<Position> でゴールから逆順に積んでスタート順に復元
private func (PathFinder pf) reconstructPath(Position start, Position goal) (List<Position>, err) {
    var st = new Stack<Position>()
    var cur = goal
    for !cur.equals(start) {
        st.push(cur)
        cur = pf.parentOf(cur)?
    }
    st.push(start)

    var route = new List<Position>()
    for !st.isEmpty() {
        route.add(st.pop()?)
    }
    return route, nil
}
```

---

## 例 3：`@cache` ＆ `@bench` ＆ `for i in 1..=n`（高速メモ化＋ベンチマーク）

### `demo/ArcanaMath.magie`

```go
@cache
public func fib(int n) int =>
    n <= 1 ? n : fib(n - 1) + fib(n - 2)

@bench
public func runBenchmark() {
    for i in 1..=10 {
        var val = fib(i * 4)
        var parity = val % 2 == 0 ? "EVEN" : "ODD"
        println($"fib({i * 4}) = {val} [{parity}]")
    }
}

public func main() int {
    runBenchmark()
    return 0
}
```
