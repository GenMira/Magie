use crate::ir::{
    ClassFile, ConstructorDef, FieldDef, GrimoireProject, ImportEntry, InvariantDef, MethodDef,
    ParamDef, StructDef, StructMember, Visibility,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPreset {
    pub id: String,
    pub title: String,
    pub description: String,
    pub project: GrimoireProject,
}

pub fn builtin_project_presets() -> Vec<ProjectPreset> {
    vec![
        ProjectPreset {
            id: "school_student".into(),
            title: "School (Student OOP + Invariant)".into(),
            description: "Main.circle と Student.circle の2平面構成。不変条件(1<=grade<=4)・月構造体(Profile)・コンストラクタ小円・5つのメソッドを実装".into(),
            project: GrimoireProject {
                name: "School Grimoire".into(),
                entry_class: "Main".into(),
                files: vec![
                    ClassFile {
                        id: "school/Student.circle".into(),
                        package: "school".into(),
                        class_name: "Student".into(),
                        is_entry: false,
                        summary: "学生エンティティ（氏名・学年・学部・契約不変条件）".into(),
                        imports: vec![ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        }],
                        extends: None,
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:grade_range".into(),
                            expr: "grade >= 1 && grade <= 4".into(),
                            message: "学年は 1〜4 年の範囲でなければならない".into(),
                        }],
                        fields: vec![
                            FieldDef {
                                id: "fld:name".into(),
                                name: "name".into(),
                                ty: "string".into(),
                                visibility: Visibility::Private,
                                default_expr: Some("\"Unknown\"".into()),
                            },
                            FieldDef {
                                id: "fld:grade".into(),
                                name: "grade".into(),
                                ty: "int".into(),
                                visibility: Visibility::Private,
                                default_expr: Some("1".into()),
                            },
                            FieldDef {
                                id: "fld:affiliation".into(),
                                name: "affiliation".into(),
                                ty: "string".into(),
                                visibility: Visibility::Private,
                                default_expr: Some("\"General\"".into()),
                            },
                            FieldDef {
                                id: "fld:profile".into(),
                                name: "profile".into(),
                                ty: "Profile".into(),
                                visibility: Visibility::Private,
                                default_expr: None,
                            },
                        ],
                        structs: vec![StructDef {
                            id: "moon:Profile".into(),
                            name: "Profile".into(),
                            members: vec![
                                StructMember {
                                    name: "studentId".into(),
                                    ty: "int".into(),
                                    default_expr: Some("1000".into()),
                                },
                                StructMember {
                                    name: "credits".into(),
                                    ty: "int".into(),
                                    default_expr: Some("0".into()),
                                },
                            ],
                        }],
                        constructor: Some(ConstructorDef {
                            id: "ctor:Student".into(),
                            params: vec![
                                ParamDef { name: "name".into(), ty: "string".into() },
                                ParamDef { name: "grade".into(), ty: "int".into() },
                                ParamDef { name: "affiliation".into(), ty: "string".into() },
                            ],
                            body: vec![
                                "this.name = name".into(),
                                "this.grade = grade".into(),
                                "this.affiliation = affiliation".into(),
                                "this.profile.studentId = 202601".into(),
                                "this.profile.credits = 32".into(),
                            ],
                        }),
                        methods: vec![
                            MethodDef {
                                id: "m:getName".into(),
                                name: "getName".into(),
                                return_type: "string".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.name".into()],
                            },
                            MethodDef {
                                id: "m:getGrade".into(),
                                name: "getGrade".into(),
                                return_type: "int".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.grade".into()],
                            },
                            MethodDef {
                                id: "m:getAffiliation".into(),
                                name: "getAffiliation".into(),
                                return_type: "string".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.affiliation".into()],
                            },
                            MethodDef {
                                id: "m:updateGrade".into(),
                                name: "updateGrade".into(),
                                return_type: "void".into(),
                                params: vec![ParamDef { name: "nextGrade".into(), ty: "int".into() }],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec![
                                    "this.grade = nextGrade".into(),
                                    "printf(\"[Student] %s promoted to Grade %d\\n\", this.name, this.grade)".into(),
                                ],
                            },
                            MethodDef {
                                id: "m:updateAffiliation".into(),
                                name: "updateAffiliation".into(),
                                return_type: "void".into(),
                                params: vec![ParamDef { name: "nextDept".into(), ty: "string".into() }],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec![
                                    "this.affiliation = nextDept".into(),
                                    "printf(\"[Student] %s moved to %s\\n\", this.name, this.affiliation)".into(),
                                ],
                            },
                        ],
                    },
                    ClassFile {
                        id: "school/Main.circle".into(),
                        package: "school".into(),
                        class_name: "Main".into(),
                        is_entry: true,
                        summary: "エントリポイント魔法陣（Student インスタンスを召喚して操作）".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Student".into(),
                                target: "school.Student".into(),
                                is_stdlib: false,
                            },
                        ],
                        extends: None,
                        implements: vec![],
                        invariants: vec![],
                        fields: vec![],
                        structs: vec![],
                        constructor: None,
                        methods: vec![MethodDef {
                            id: "m:main".into(),
                            name: "main".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec![
                                "Student s = new Student(\"Miram\", 2, \"Computer Science\")".into(),
                                "printf(\"Name=%s, Grade=%d, Dept=%s\\n\", s.getName(), s.getGrade(), s.getAffiliation())".into(),
                                "s.updateGrade(3)".into(),
                                "s.updateAffiliation(\"Arcane Informatics\")".into(),
                                "printf(\"After -> Grade=%d, Dept=%s\\n\", s.getGrade(), s.getAffiliation())".into(),
                                "return 0".into(),
                            ],
                        }],
                    },
                ],
            },
        },
        ProjectPreset {
            id: "rpg_inheritance".into(),
            title: "Astral RPG (継承 extends + 契約)".into(),
            description: "Main.circle / Character.circle / Mage.circle の3平面構成。六芒星の上三角で extends Character を継承！".into(),
            project: GrimoireProject {
                name: "Astral RPG".into(),
                entry_class: "Main".into(),
                files: vec![
                    ClassFile {
                        id: "rpg/Character.circle".into(),
                        package: "rpg".into(),
                        class_name: "Character".into(),
                        is_entry: false,
                        summary: "基底キャラクタークラス".into(),
                        imports: vec![ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        }],
                        extends: None,
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:hp".into(),
                            expr: "hp >= 0".into(),
                            message: "HPは0以上でなければならない".into(),
                        }],
                        fields: vec![
                            FieldDef {
                                id: "fld:name".into(),
                                name: "name".into(),
                                ty: "string".into(),
                                visibility: Visibility::Public,
                                default_expr: Some("\"Adventurer\"".into()),
                            },
                            FieldDef {
                                id: "fld:hp".into(),
                                name: "hp".into(),
                                ty: "int".into(),
                                visibility: Visibility::Public,
                                default_expr: Some("100".into()),
                            },
                        ],
                        structs: vec![],
                        constructor: Some(ConstructorDef {
                            id: "ctor:Character".into(),
                            params: vec![
                                ParamDef { name: "name".into(), ty: "string".into() },
                                ParamDef { name: "hp".into(), ty: "int".into() },
                            ],
                            body: vec!["this.name = name".into(), "this.hp = hp".into()],
                        }),
                        methods: vec![MethodDef {
                            id: "m:damage".into(),
                            name: "damage".into(),
                            return_type: "void".into(),
                            params: vec![ParamDef { name: "amount".into(), ty: "int".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "if (this.hp >= amount) this.hp = this.hp - amount else this.hp = 0".into(),
                                "printf(\"%s took %d dmg (HP=%d)\\n\", this.name, amount, this.hp)".into(),
                            ],
                        }],
                    },
                    ClassFile {
                        id: "rpg/Mage.circle".into(),
                        package: "rpg".into(),
                        class_name: "Mage".into(),
                        is_entry: false,
                        summary: "Character を継承した魔導師クラス".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Character".into(),
                                target: "rpg.Character".into(),
                                is_stdlib: false,
                            },
                        ],
                        extends: Some("Character".into()),
                        implements: vec!["Caster".into()],
                        invariants: vec![InvariantDef {
                            id: "inv:mana".into(),
                            expr: "mana >= 0".into(),
                            message: "魔力は0以上でなければならない".into(),
                        }],
                        fields: vec![FieldDef {
                            id: "fld:mana".into(),
                            name: "mana".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("80".into()),
                        }],
                        structs: vec![StructDef {
                            id: "moon:Focus".into(),
                            name: "Focus".into(),
                            members: vec![StructMember {
                                name: "amplifier".into(),
                                ty: "int".into(),
                                default_expr: Some("2".into()),
                            }],
                        }],
                        constructor: Some(ConstructorDef {
                            id: "ctor:Mage".into(),
                            params: vec![
                                ParamDef { name: "name".into(), ty: "string".into() },
                                ParamDef { name: "hp".into(), ty: "int".into() },
                                ParamDef { name: "mana".into(), ty: "int".into() },
                            ],
                            body: vec![
                                "this.name = name".into(),
                                "this.hp = hp".into(),
                                "this.mana = mana".into(),
                            ],
                        }),
                        methods: vec![
                            MethodDef {
                                id: "m:cast".into(),
                                name: "cast".into(),
                                return_type: "void".into(),
                                params: vec![ParamDef { name: "cost".into(), ty: "int".into() }],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec![
                                    "if (this.mana >= cost) this.mana = this.mana - cost".into(),
                                    "printf(\"[Mage] %s casts Starlight! MP=%d\\n\", this.name, this.mana)".into(),
                                ],
                            },
                            MethodDef {
                                id: "m:meditate".into(),
                                name: "meditate".into(),
                                return_type: "void".into(),
                                params: vec![ParamDef { name: "gain".into(), ty: "int".into() }],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec![
                                    "this.mana = this.mana + gain".into(),
                                    "printf(\"[Mage] %s meditates (+%d -> MP=%d)\\n\", this.name, gain, this.mana)".into(),
                                ],
                            },
                        ],
                    },
                    ClassFile {
                        id: "rpg/Main.circle".into(),
                        package: "rpg".into(),
                        class_name: "Main".into(),
                        is_entry: true,
                        summary: "戦闘シミュレーション起動平面".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Mage".into(),
                                target: "rpg.Mage".into(),
                                is_stdlib: false,
                            },
                        ],
                        extends: None,
                        implements: vec![],
                        invariants: vec![],
                        fields: vec![],
                        structs: vec![],
                        constructor: None,
                        methods: vec![MethodDef {
                            id: "m:main".into(),
                            name: "main".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec![
                                "Mage aria = new Mage(\"Aria\", 100, 60)".into(),
                                "aria.cast(25)".into(),
                                "aria.damage(30)".into(),
                                "aria.meditate(40)".into(),
                                "aria.cast(50)".into(),
                                "return 0".into(),
                            ],
                        }],
                    },
                ],
            },
        },
    ]
}
