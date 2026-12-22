use crate::c_parse::parse_c_program;
use crate::ir::Program;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetInfo {
    pub id: String,
    pub title: String,
    pub description: String,
    pub program: Program,
}

pub fn builtin_presets() -> Vec<PresetInfo> {
    vec![
        make_preset(
            "oop_mage",
            "Spellcaster (OOP)",
            "魔導具クラス Mage（フィールド＋メソッド衛星円）を召喚して詠唱するオブジェクト指向魔法陣",
            r#"#include <stdio.h>
/* Celestial OOP Grimoire: ClassCircle with Fields & Methods */

class Mage {
    int hp = 100;
    int mana = 60;

    void cast(int cost) {
        if (mana >= cost) {
            mana = mana - cost;
            printf("Cast Astral Ray! remaining mana=%d\n", mana);
        } else {
            printf("Mana depleted! (%d < %d)\n", mana, cost);
        }
    }

    void meditate(int gain) {
        mana = mana + gain;
        printf("Meditate +%d -> mana=%d\n", gain, mana);
    }
}

int main() {
    Mage aria;
    aria.cast(25);
    aria.cast(40);
    aria.meditate(30);
    aria.cast(40);
    return 0;
}
"#,
        ),
        make_preset(
            "fibonacci",
            "Fibonacci Recursion",
            "再帰する衛星関数円 fib(n) とV字接線リンクで構成された天体魔法陣",
            r#"#include <stdio.h>
/* Recursive Satellite Circle */

int fib(int n) {
    if (n <= 1) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

int main() {
    int i = 0;
    for (i = 0; i < 8; i = i + 1) {
        int val = fib(i);
        printf("fib(%d) = %d\n", i, val);
    }
    return 0;
}
"#,
        ),
        make_preset(
            "fizzbuzz",
            "FizzBuzz Epicycles",
            "for / if-else の多重偏心小円と剰余演算子シンボルで組む FizzBuzz",
            r#"#include <stdio.h>
/* Epicycle Branching Circle */

int main() {
    int n = 15, i = 1;
    for (i = 1; i <= n; i = i + 1) {
        if (i % 15 == 0) {
            printf("FizzBuzz\n");
        } else {
            if (i % 3 == 0) {
                printf("Fizz\n");
            } else {
                if (i % 5 == 0) {
                    printf("Buzz\n");
                } else {
                    printf("%d\n", i);
                }
            }
        }
    }
    return 0;
}
"#,
        ),
        make_preset(
            "hello",
            "Hello Astral",
            "最小構成の入門魔法陣（変数核と出力術式）",
            r#"#include <stdio.h>
/* First Invocation Circle */

int main() {
    int power = 7 * 6;
    printf("Astral Circle Awakened! power=%d\n", power);
    return 0;
}
"#,
        ),
    ]
}

fn make_preset(id: &str, title: &str, description: &str, src: &str) -> PresetInfo {
    let mut program = parse_c_program(src).expect("Builtin preset must parse cleanly");
    program.name = title.to_string();
    program.rebuild_links();
    PresetInfo {
        id: id.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        program,
    }
}
