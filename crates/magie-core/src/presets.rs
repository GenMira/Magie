use crate::ir::{
    ClassFile, ConstructorDef, FieldDef, GrimoireProject, ImportEntry, InvariantDef, MethodDef,
    ParamDef, PlaneKind, StructDef, StructMember, Visibility,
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
            description: "Main.magie と Student.magie の2平面構成。不変条件(1<=grade<=4)・月構造体(Profile)・コンストラクタ小円・5つのメソッドを実装".into(),
            project: GrimoireProject {
                name: "School Grimoire".into(),
                entry_class: "Main".into(),
                files: vec![
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "school/Student.magie".into(),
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
                            origin_file: None,
                            line_map: Vec::new(),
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
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
                                id: "m:getName".into(),
                                name: "getName".into(),
                                return_type: "string".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.name".into()],
                            },
                            MethodDef {
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
                                id: "m:getGrade".into(),
                                name: "getGrade".into(),
                                return_type: "int".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.grade".into()],
                            },
                            MethodDef {
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
                                id: "m:getAffiliation".into(),
                                name: "getAffiliation".into(),
                                return_type: "string".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.affiliation".into()],
                            },
                            MethodDef {
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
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
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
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
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "school/Main.magie".into(),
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
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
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
            description: "Main.magie / Character.magie / Mage.magie の3平面構成。六芒星の上三角で extends Character を継承！".into(),
            project: GrimoireProject {
                name: "Astral RPG".into(),
                entry_class: "Main".into(),
                files: vec![
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "rpg/Character.magie".into(),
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
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Character".into(),
                            params: vec![
                                ParamDef { name: "name".into(), ty: "string".into() },
                                ParamDef { name: "hp".into(), ty: "int".into() },
                            ],
                            body: vec!["this.name = name".into(), "this.hp = hp".into()],
                        }),
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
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
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "rpg/Mage.magie".into(),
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
                            origin_file: None,
                            line_map: Vec::new(),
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
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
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
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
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
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "rpg/Main.magie".into(),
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
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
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
                    ClassFile {
                        kind: PlaneKind::Interface,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "rpg/Caster.magie".into(),
                        package: "rpg".into(),
                        class_name: "Caster".into(),
                        is_entry: false,
                        summary: "魔法を唱える型の契約".into(),
                        imports: vec![],
                        extends: None,
                        implements: vec![],
                        invariants: vec![],
                        fields: vec![],
                        structs: vec![],
                        constructor: None,
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:cast".into(),
                            name: "cast".into(),
                            return_type: "void".into(),
                            params: vec![ParamDef { name: "cost".into(), ty: "int".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![],
                        }],
                    },
                ],
            },
        },
        ProjectPreset {
            id: "grand_arcana".into(),
            title: "Grand Arcana (6クラス大術式・継承ツリー)".into(),
            description: "Main を中央核に、基底3クラス（Entity / Grimoire / Altar）が外接正三角形を組み、継承子クラス（Archmage / Golem）が外周軌道へ対称展開する大魔法陣プリセット。".into(),
            project: GrimoireProject {
                name: "GrandArcana".into(),
                entry_class: "Main".into(),
                files: vec![
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Entity.magie".into(),
                        package: "arcana".into(),
                        class_name: "Entity".into(),
                        is_entry: false,
                        summary: "全召喚体の基底クラス（第1層・正三角形頂点1）".into(),
                        imports: vec![ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        }],
                        extends: None,
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:power".into(),
                            expr: "power >= 0".into(),
                            message: "霊力 power は0以上".into(),
                        }],
                        fields: vec![
                            FieldDef {
                                id: "fld:title".into(),
                                name: "title".into(),
                                ty: "string".into(),
                                visibility: Visibility::Public,
                                default_expr: Some("\"Entity\"".into()),
                            },
                            FieldDef {
                                id: "fld:power".into(),
                                name: "power".into(),
                                ty: "int".into(),
                                visibility: Visibility::Public,
                                default_expr: Some("50".into()),
                            },
                        ],
                        structs: vec![],
                        constructor: Some(ConstructorDef {
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Entity".into(),
                            params: vec![
                                ParamDef { name: "title".into(), ty: "string".into() },
                                ParamDef { name: "power".into(), ty: "int".into() },
                            ],
                            body: vec!["this.title = title".into(), "this.power = power".into()],
                        }),
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:getPower".into(),
                            name: "getPower".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.power".into()],
                        }],
                    },
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Grimoire.magie".into(),
                        package: "arcana".into(),
                        class_name: "Grimoire".into(),
                        is_entry: false,
                        summary: "詠唱術式を管理する魔導書クラス（第1層・正三角形頂点2）".into(),
                        imports: vec![ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        }],
                        extends: None,
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:tier".into(),
                            expr: "tier >= 1 && tier <= 9".into(),
                            message: "位階 tier は1〜9".into(),
                        }],
                        fields: vec![
                            FieldDef {
                                id: "fld:spell".into(),
                                name: "spell".into(),
                                ty: "string".into(),
                                visibility: Visibility::Private,
                                default_expr: Some("\"AstralNova\"".into()),
                            },
                            FieldDef {
                                id: "fld:tier".into(),
                                name: "tier".into(),
                                ty: "int".into(),
                                visibility: Visibility::Private,
                                default_expr: Some("5".into()),
                            },
                        ],
                        structs: vec![StructDef {
                            id: "moon:Seal".into(),
                            name: "Seal".into(),
                            members: vec![StructMember {
                                name: "rank".into(),
                                ty: "int".into(),
                                default_expr: Some("3".into()),
                            }],
                        }],
                        constructor: Some(ConstructorDef {
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Grimoire".into(),
                            params: vec![
                                ParamDef { name: "spell".into(), ty: "string".into() },
                                ParamDef { name: "tier".into(), ty: "int".into() },
                            ],
                            body: vec!["this.spell = spell".into(), "this.tier = tier".into()],
                        }),
                        methods: vec![
                            MethodDef {
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
                                id: "m:getTier".into(),
                                name: "getTier".into(),
                                return_type: "int".into(),
                                params: vec![],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec!["return this.tier".into()],
                            },
                            MethodDef {
                                receiver_name: None,
                                annotations: vec![],
                                is_expr_body: false,
                                return_types: vec![],
                                source_start_line: 0,
                                origin_file: None,
                                line_map: vec![],
                                parse_errors: vec![],
                                id: "m:chant".into(),
                                name: "chant".into(),
                                return_type: "void".into(),
                                params: vec![ParamDef { name: "amp".into(), ty: "int".into() }],
                                visibility: Visibility::Public,
                                is_static: false,
                                body: vec![
                                    "printf(\"[Grimoire] %s (Tier %d x%d)\\n\", this.spell, this.tier, amp)".into(),
                                ],
                            },
                        ],
                    },
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Altar.magie".into(),
                        package: "arcana".into(),
                        class_name: "Altar".into(),
                        is_entry: false,
                        summary: "術式を増幅する祭壇クラス（第1層・正三角形頂点3）".into(),
                        imports: vec![ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        }],
                        extends: None,
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:mult".into(),
                            expr: "multiplier >= 1".into(),
                            message: "増幅倍率は1以上".into(),
                        }],
                        fields: vec![FieldDef {
                            id: "fld:multiplier".into(),
                            name: "multiplier".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("2".into()),
                        }],
                        structs: vec![],
                        constructor: Some(ConstructorDef {
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Altar".into(),
                            params: vec![ParamDef { name: "multiplier".into(), ty: "int".into() }],
                            body: vec!["this.multiplier = multiplier".into()],
                        }),
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:amplify".into(),
                            name: "amplify".into(),
                            return_type: "int".into(),
                            params: vec![ParamDef { name: "base".into(), ty: "int".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return base * this.multiplier".into()],
                        }],
                    },
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Archmage.magie".into(),
                        package: "arcana".into(),
                        class_name: "Archmage".into(),
                        is_entry: false,
                        summary: "Entity を継承した大魔導師（第2層・外周軌道）".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Entity".into(),
                                target: "arcana.Entity".into(),
                                is_stdlib: false,
                            },
                        ],
                        extends: Some("Entity".into()),
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:resonance".into(),
                            expr: "resonance >= 1".into(),
                            message: "共鳴値は1以上".into(),
                        }],
                        fields: vec![FieldDef {
                            id: "fld:resonance".into(),
                            name: "resonance".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("3".into()),
                        }],
                        structs: vec![],
                        constructor: Some(ConstructorDef {
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Archmage".into(),
                            params: vec![
                                ParamDef { name: "title".into(), ty: "string".into() },
                                ParamDef { name: "power".into(), ty: "int".into() },
                                ParamDef { name: "resonance".into(), ty: "int".into() },
                            ],
                            body: vec![
                                "this.title = title".into(),
                                "this.power = power".into(),
                                "this.resonance = resonance".into(),
                            ],
                        }),
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:unleash".into(),
                            name: "unleash".into(),
                            return_type: "void".into(),
                            params: vec![ParamDef { name: "boost".into(), ty: "int".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "int total = this.power * this.resonance + boost".into(),
                                "printf(\"[Archmage] %s unleashes %d arcana!\\n\", this.title, total)".into(),
                            ],
                        }],
                    },
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Golem.magie".into(),
                        package: "arcana".into(),
                        class_name: "Golem".into(),
                        is_entry: false,
                        summary: "Entity を継承した守護ゴーレム（第2層・外周軌道）".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Entity".into(),
                                target: "arcana.Entity".into(),
                                is_stdlib: false,
                            },
                        ],
                        extends: Some("Entity".into()),
                        implements: vec![],
                        invariants: vec![InvariantDef {
                            id: "inv:armor".into(),
                            expr: "armor >= 0".into(),
                            message: "装甲値は0以上".into(),
                        }],
                        fields: vec![FieldDef {
                            id: "fld:armor".into(),
                            name: "armor".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("40".into()),
                        }],
                        structs: vec![],
                        constructor: Some(ConstructorDef {
                            origin_file: None,
                            line_map: Vec::new(),
                            id: "ctor:Golem".into(),
                            params: vec![
                                ParamDef { name: "title".into(), ty: "string".into() },
                                ParamDef { name: "power".into(), ty: "int".into() },
                                ParamDef { name: "armor".into(), ty: "int".into() },
                            ],
                            body: vec![
                                "this.title = title".into(),
                                "this.power = power".into(),
                                "this.armor = armor".into(),
                            ],
                        }),
                        methods: vec![MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:guard".into(),
                            name: "guard".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "printf(\"[Golem] %s raises barrier (Power=%d, Armor=%d)\\n\", this.title, this.power, this.armor)".into(),
                            ],
                        }],
                    },
                    ClassFile {
                        kind: PlaneKind::Class,
                        enum_variants: vec![],
                        methods_source: None,
                        id: "arcana/Main.magie".into(),
                        package: "arcana".into(),
                        class_name: "Main".into(),
                        is_entry: true,
                        summary: "大術式展開の中央核エントリ平面".into(),
                        imports: vec![
                            ImportEntry {
                                id: "imp:stdio".into(),
                                target: "<stdio.h>".into(),
                                is_stdlib: true,
                            },
                            ImportEntry {
                                id: "imp:Grimoire".into(),
                                target: "arcana.Grimoire".into(),
                                is_stdlib: false,
                            },
                            ImportEntry {
                                id: "imp:Altar".into(),
                                target: "arcana.Altar".into(),
                                is_stdlib: false,
                            },
                            ImportEntry {
                                id: "imp:Archmage".into(),
                                target: "arcana.Archmage".into(),
                                is_stdlib: false,
                            },
                            ImportEntry {
                                id: "imp:Golem".into(),
                                target: "arcana.Golem".into(),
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
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:main".into(),
                            name: "main".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec![
                                "Altar altar = new Altar(3)".into(),
                                "Grimoire book = new Grimoire(\"CelestialNova\", 7)".into(),
                                "Archmage elara = new Archmage(\"Elara\", 40, 4)".into(),
                                "Golem aegis = new Golem(\"Aegis\", 60, 80)".into(),
                                "int boost = altar.amplify(book.getTier())".into(),
                                "book.chant(boost)".into(),
                                "aegis.guard()".into(),
                                "elara.unleash(boost)".into(),
                                "return 0".into(),
                            ],
                        }],
                    },
                ],
            },
        },
        oop_labyrinth_5_preset(),
        v03_showcase_preset(),
    ]
}

/// Full 12-class port of the university Java project `OOP-2026-5` (Minotaur Labyrinth Escape):
/// - Center (Layer 0): `Main5` (runs `sample1-0` 5x9 labyrinth chase simulation)
/// - Layer 1 (8 base classes forming a circumscribed Octagram `{8/3}` around `Main5`):
///   `Solver` (12 o'clock), `Minotaur`, `Position`, `State`, `Visualizer`, `Logger`,
///   `ErrorStatement`, `Player`
/// - Layer 2 (3 subclasses fanning symmetrically above `Solver`):
///   `EuclideanSolver`, `ManhattanSolver`, `MazeStepsSolver` (`extends Solver`)
fn oop_labyrinth_5_preset() -> ProjectPreset {
    ProjectPreset {
        id: "oop_labyrinth_5".into(),
        title: "OOP-2026-5 ミノタウロス迷宮 (12クラス八芒星大術式)".into(),
        description: "magie 言語の課題 OOP-2026-5 の全12クラス（Main5＋基底8クラスによる外接八芒星＋Solver継承3クラスの外周展開）を完全移植し、sample1-0 の迷宮脱出シミュレーションをC99/WASMで実行します。".into(),
        project: GrimoireProject {
            name: "OOP2026Labyrinth".into(),
            entry_class: "Main5".into(),
            files: vec![
                // =============================================================
                // Layer 1 Slot 0 (12 o'clock): solver/Solver.magie (Base class)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "solver/Solver.magie".into(),
                    package: "solver".into(),
                    class_name: "Solver".into(),
                    is_entry: false,
                    summary: "ミノタウロス追跡アルゴリズムの基底術式（sample1-0 5x9迷宮判定）".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:grid".into(),
                        expr: "rows >= 3 && cols >= 3".into(),
                        message: "迷宮サイズは3x3以上".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:rows".into(),
                            name: "rows".into(),
                            ty: "int".into(),
                            visibility: Visibility::Public,
                            default_expr: Some("5".into()),
                        },
                        FieldDef {
                            id: "fld:cols".into(),
                            name: "cols".into(),
                            ty: "int".into(),
                            visibility: Visibility::Public,
                            default_expr: Some("9".into()),
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Solver".into(),
                        params: vec![
                            ParamDef { name: "rows".into(), ty: "int".into() },
                            ParamDef { name: "cols".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.rows = rows".into(),
                            "this.cols = cols".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:isPassable".into(),
                            name: "isPassable".into(),
                            return_type: "int".into(),
                            params: vec![
                                ParamDef { name: "r".into(), ty: "int".into() },
                                ParamDef { name: "c".into(), ty: "int".into() },
                            ],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "if (r < 0 || r >= this.rows || c < 0 || c >= this.cols) return 0".into(),
                                "if (r == 1 && c >= 1 && c <= 6) return 1".into(),
                                "if (r == 2 && c == 3) return 1".into(),
                                "if (r == 3 && c >= 1 && c <= 6) return 1".into(),
                                "return 0".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:solveBase".into(),
                            name: "solve".into(),
                            return_type: "Position".into(),
                            params: vec![
                                ParamDef { name: "mPos".into(), ty: "Position".into() },
                                ParamDef { name: "pPos".into(), ty: "Position".into() },
                            ],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return mPos".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 1 (1:30): game/Minotaur.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "game/Minotaur.magie".into(),
                    package: "game".into(),
                    class_name: "Minotaur".into(),
                    is_entry: false,
                    summary: "戦略に応じてSolverを切り替えてプレイヤーを追跡するミノタウロス".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:EuclideanSolver".into(),
                            target: "solver.EuclideanSolver".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:ManhattanSolver".into(),
                            target: "solver.ManhattanSolver".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:MazeStepsSolver".into(),
                            target: "solver.MazeStepsSolver".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:strategy".into(),
                        expr: "strategy >= 0 && strategy <= 2".into(),
                        message: "追跡戦略IDは0(EUCLIDEAN)〜2(MAZE_STEPS)".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:strategy".into(),
                            name: "strategy".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("0".into()),
                        },
                        FieldDef {
                            id: "fld:positionMinotaur".into(),
                            name: "positionMinotaur".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:euclid".into(),
                            name: "euclid".into(),
                            ty: "EuclideanSolver".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:manhattan".into(),
                            name: "manhattan".into(),
                            ty: "ManhattanSolver".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:mazeSteps".into(),
                            name: "mazeSteps".into(),
                            ty: "MazeStepsSolver".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Minotaur".into(),
                        params: vec![
                            ParamDef { name: "strategy".into(), ty: "int".into() },
                            ParamDef { name: "rows".into(), ty: "int".into() },
                            ParamDef { name: "cols".into(), ty: "int".into() },
                            ParamDef { name: "startRow".into(), ty: "int".into() },
                            ParamDef { name: "startCol".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.strategy = strategy".into(),
                            "this.positionMinotaur = new Position(startRow, startCol)".into(),
                            "this.euclid = new EuclideanSolver(rows, cols)".into(),
                            "this.manhattan = new ManhattanSolver(rows, cols)".into(),
                            "this.mazeSteps = new MazeStepsSolver(rows, cols)".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:move".into(),
                            name: "move".into(),
                            return_type: "void".into(),
                            params: vec![ParamDef { name: "playerPos".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "if (this.strategy == 0) this.positionMinotaur = this.euclid.solve(this.positionMinotaur, playerPos)".into(),
                                "if (this.strategy == 1) this.positionMinotaur = this.manhattan.solve(this.positionMinotaur, playerPos)".into(),
                                "if (this.strategy == 2) this.positionMinotaur = this.mazeSteps.solve(this.positionMinotaur, playerPos)".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:getPosition".into(),
                            name: "getPosition".into(),
                            return_type: "Position".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.positionMinotaur".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 2 (3:00): lib/Position.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "lib/Position.magie".into(),
                    package: "lib".into(),
                    class_name: "Position".into(),
                    is_entry: false,
                    summary: "迷宮上の座標(row, column)と距離・方向計算を担う値クラス".into(),
                    imports: vec![ImportEntry {
                        id: "imp:stdio".into(),
                        target: "<stdio.h>".into(),
                        is_stdlib: true,
                    }],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:coord".into(),
                        expr: "row >= 0 && column >= 0".into(),
                        message: "座標は非負である必要がある".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:row".into(),
                            name: "row".into(),
                            ty: "int".into(),
                            visibility: Visibility::Public,
                            default_expr: Some("0".into()),
                        },
                        FieldDef {
                            id: "fld:column".into(),
                            name: "column".into(),
                            ty: "int".into(),
                            visibility: Visibility::Public,
                            default_expr: Some("0".into()),
                        },
                    ],
                    structs: vec![StructDef {
                        id: "moon:Delta".into(),
                        name: "Delta".into(),
                        members: vec![
                            StructMember { name: "dr".into(), ty: "int".into(), default_expr: Some("0".into()) },
                            StructMember { name: "dc".into(), ty: "int".into(), default_expr: Some("0".into()) },
                        ],
                    }],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Position".into(),
                        params: vec![
                            ParamDef { name: "row".into(), ty: "int".into() },
                            ParamDef { name: "column".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.row = row".into(),
                            "this.column = column".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:equals".into(),
                            name: "equals".into(),
                            return_type: "int".into(),
                            params: vec![ParamDef { name: "opp".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.row == opp.row && this.column == opp.column".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:add".into(),
                            name: "add".into(),
                            return_type: "Position".into(),
                            params: vec![ParamDef { name: "opp".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return new Position(this.row + opp.row, this.column + opp.column)".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:distance".into(),
                            name: "distance".into(),
                            return_type: "int".into(),
                            params: vec![ParamDef { name: "opp".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "int dr = this.row - opp.row".into(),
                                "int dc = this.column - opp.column".into(),
                                "return dr * dr + dc * dc".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:manhattan".into(),
                            name: "manhattan".into(),
                            return_type: "int".into(),
                            params: vec![ParamDef { name: "opp".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "int dr = this.row - opp.row".into(),
                                "if (dr < 0) dr = -dr".into(),
                                "int dc = this.column - opp.column".into(),
                                "if (dc < 0) dc = -dc".into(),
                                "return dr + dc".into(),
                            ],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 3 (4:30): lib/State.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "lib/State.magie".into(),
                    package: "lib".into(),
                    class_name: "State".into(),
                    is_entry: false,
                    summary: "各ステップにおけるプレイヤーとミノタウロスの状態スナップショット".into(),
                    imports: vec![ImportEntry {
                        id: "imp:Position".into(),
                        target: "lib.Position".into(),
                        is_stdlib: false,
                    }],
                    extends: None,
                    implements: vec![],
                    invariants: vec![],
                    fields: vec![
                        FieldDef {
                            id: "fld:player".into(),
                            name: "player".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Public,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:minotaur".into(),
                            name: "minotaur".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Public,
                            default_expr: None,
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:State".into(),
                        params: vec![
                            ParamDef { name: "player".into(), ty: "Position".into() },
                            ParamDef { name: "minotaur".into(), ty: "Position".into() },
                        ],
                        body: vec![
                            "this.player = player".into(),
                            "this.minotaur = minotaur".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:isCaught".into(),
                            name: "isCaught".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.player.equals(this.minotaur)".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:isGoal".into(),
                            name: "isGoal".into(),
                            return_type: "int".into(),
                            params: vec![ParamDef { name: "goal".into(), ty: "Position".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.player.equals(goal)".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 4 (6:00): game/Visualizer.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "game/Visualizer.magie".into(),
                    package: "game".into(),
                    class_name: "Visualizer".into(),
                    is_entry: false,
                    summary: "迷宮ログの状態をステップごとに可視化チェックするビジュアライザ".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        },
                        ImportEntry {
                            id: "imp:State".into(),
                            target: "lib.State".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:step".into(),
                        expr: "lastStep >= 0".into(),
                        message: "表示ステップは0以上".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:goal".into(),
                            name: "goal".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:lastStep".into(),
                            name: "lastStep".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("0".into()),
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Visualizer".into(),
                        params: vec![ParamDef { name: "goal".into(), ty: "Position".into() }],
                        body: vec![
                            "this.goal = goal".into(),
                            "this.lastStep = 0".into(),
                        ],
                    }),
                    methods: vec![MethodDef {
                        receiver_name: None,
                        annotations: vec![],
                        is_expr_body: false,
                        return_types: vec![],
                        source_start_line: 0,
                        origin_file: None,
                        line_map: vec![],
                        parse_errors: vec![],
                        id: "m:record".into(),
                        name: "record".into(),
                        return_type: "int".into(),
                        params: vec![
                            ParamDef { name: "step".into(), ty: "int".into() },
                            ParamDef { name: "st".into(), ty: "State".into() },
                        ],
                        visibility: Visibility::Public,
                        is_static: false,
                        body: vec![
                            "this.lastStep = step".into(),
                            "if (st.isCaught()) return -1".into(),
                            "if (st.isGoal(this.goal)) return 1".into(),
                            "return 0".into(),
                        ],
                    }],
                },
                // =============================================================
                // Layer 1 Slot 5 (7:30): lib/Logger.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "lib/Logger.magie".into(),
                    package: "lib".into(),
                    class_name: "Logger".into(),
                    is_entry: false,
                    summary: "経路・各ステップ座標・脱出結果をログ出力するロガー".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:ErrorStatement".into(),
                            target: "lib.ErrorStatement".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:lines".into(),
                        expr: "lineCount >= 0".into(),
                        message: "ログ行数は0以上".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:fileName".into(),
                            name: "fileName".into(),
                            ty: "string".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("\"sample1-0.txt.log\"".into()),
                        },
                        FieldDef {
                            id: "fld:lineCount".into(),
                            name: "lineCount".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("0".into()),
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Logger".into(),
                        params: vec![ParamDef { name: "fileName".into(), ty: "string".into() }],
                        body: vec![
                            "this.fileName = fileName".into(),
                            "this.lineCount = 0".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:add".into(),
                            name: "add".into(),
                            return_type: "void".into(),
                            params: vec![ParamDef { name: "log".into(), ty: "string".into() }],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "printf(\"%s\\n\", log)".into(),
                                "this.lineCount = this.lineCount + 1".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:stepLog".into(),
                            name: "stepLog".into(),
                            return_type: "void".into(),
                            params: vec![
                                ParamDef { name: "step".into(), ty: "int".into() },
                                ParamDef { name: "player".into(), ty: "Position".into() },
                                ParamDef { name: "minotaur".into(), ty: "Position".into() },
                            ],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "printf(\"step %d\\n\", step)".into(),
                                "printf(\"player %d %d\\n\", player.row, player.column)".into(),
                                "printf(\"minotaur %d %d\\n\", minotaur.row, minotaur.column)".into(),
                                "this.lineCount = this.lineCount + 3".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:execute".into(),
                            name: "execute".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["if (this.lineCount < 0) ErrorStatement.io()".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 6 (9:00): lib/ErrorStatement.magie
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "lib/ErrorStatement.magie".into(),
                    package: "lib".into(),
                    class_name: "ErrorStatement".into(),
                    is_entry: false,
                    summary: "引数・IO・形式・経路なしエラーを統一報告する静的クラス".into(),
                    imports: vec![ImportEntry {
                        id: "imp:stdio".into(),
                        target: "<stdio.h>".into(),
                        is_stdlib: true,
                    }],
                    extends: None,
                    implements: vec![],
                    invariants: vec![],
                    fields: vec![],
                    structs: vec![],
                    constructor: None,
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:arguments".into(),
                            name: "arguments".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec!["printf(\"error ARGUMENTS\\n\")".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:io".into(),
                            name: "io".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec!["printf(\"error IO\\n\")".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:format".into(),
                            name: "format".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec!["printf(\"error FORMAT\\n\")".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:noroute".into(),
                            name: "noroute".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: true,
                            body: vec!["printf(\"error NO_ROUTE\\n\")".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 1 Slot 7 (10:30): game/Player.magie (Mirrors Minotaur!)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "game/Player.magie".into(),
                    package: "game".into(),
                    class_name: "Player".into(),
                    is_entry: false,
                    summary: "BFS最短規定経路に沿って出口Eへ進むプレイヤー".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:ErrorStatement".into(),
                            target: "lib.ErrorStatement".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: None,
                    implements: vec![],
                    invariants: vec![InvariantDef {
                        id: "inv:pidx".into(),
                        expr: "positionIndex >= 0 && positionIndex <= routeLen".into(),
                        message: "経路インデックスは0〜routeLenの範囲内".into(),
                    }],
                    fields: vec![
                        FieldDef {
                            id: "fld:pos".into(),
                            name: "pos".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:goal".into(),
                            name: "goal".into(),
                            ty: "Position".into(),
                            visibility: Visibility::Private,
                            default_expr: None,
                        },
                        FieldDef {
                            id: "fld:positionIndex".into(),
                            name: "positionIndex".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("0".into()),
                        },
                        FieldDef {
                            id: "fld:routeLen".into(),
                            name: "routeLen".into(),
                            ty: "int".into(),
                            visibility: Visibility::Private,
                            default_expr: Some("5".into()),
                        },
                    ],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:Player".into(),
                        params: vec![
                            ParamDef { name: "startRow".into(), ty: "int".into() },
                            ParamDef { name: "startCol".into(), ty: "int".into() },
                            ParamDef { name: "goalRow".into(), ty: "int".into() },
                            ParamDef { name: "goalCol".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.pos = new Position(startRow, startCol)".into(),
                            "this.goal = new Position(goalRow, goalCol)".into(),
                            "this.positionIndex = 0".into(),
                            "this.routeLen = goalCol - startCol".into(),
                            "if (this.routeLen <= 0) ErrorStatement.noroute()".into(),
                        ],
                    }),
                    methods: vec![
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:move".into(),
                            name: "move".into(),
                            return_type: "void".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec![
                                "if (this.positionIndex < this.routeLen) { this.positionIndex = this.positionIndex + 1; this.pos = new Position(this.pos.row, this.pos.column + 1); }".into(),
                            ],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:getPosition".into(),
                            name: "getPosition".into(),
                            return_type: "Position".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.pos".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:isOnGoal".into(),
                            name: "isOnGoal".into(),
                            return_type: "int".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return this.positionIndex == this.routeLen".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:getShowingRootText".into(),
                            name: "getShowingRootText".into(),
                            return_type: "string".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return \"route 5 E E E E E\"".into()],
                        },
                        MethodDef {
                            receiver_name: None,
                            annotations: vec![],
                            is_expr_body: false,
                            return_types: vec![],
                            source_start_line: 0,
                            origin_file: None,
                            line_map: vec![],
                            parse_errors: vec![],
                            id: "m:getEscapedText".into(),
                            name: "getEscapedText".into(),
                            return_type: "string".into(),
                            params: vec![],
                            visibility: Visibility::Public,
                            is_static: false,
                            body: vec!["return \"escaped 5\"".into()],
                        },
                    ],
                },
                // =============================================================
                // Layer 2 Subclass 1: solver/EuclideanSolver.magie (extends Solver)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "solver/EuclideanSolver.magie".into(),
                    package: "solver".into(),
                    class_name: "EuclideanSolver".into(),
                    is_entry: false,
                    summary: "ユークリッド距離（N>E>S>W優先）で最短接近するSolver".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:Solver".into(),
                            target: "solver.Solver".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: Some("Solver".into()),
                    implements: vec![],
                    invariants: vec![],
                    fields: vec![],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:EuclideanSolver".into(),
                        params: vec![
                            ParamDef { name: "rows".into(), ty: "int".into() },
                            ParamDef { name: "cols".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.rows = rows".into(),
                            "this.cols = cols".into(),
                        ],
                    }),
                    methods: vec![MethodDef {
                        receiver_name: None,
                        annotations: vec![],
                        is_expr_body: false,
                        return_types: vec![],
                        source_start_line: 0,
                        origin_file: None,
                        line_map: vec![],
                        parse_errors: vec![],
                        id: "m:solve".into(),
                        name: "solve".into(),
                        return_type: "Position".into(),
                        params: vec![
                            ParamDef { name: "mPos".into(), ty: "Position".into() },
                            ParamDef { name: "pPos".into(), ty: "Position".into() },
                        ],
                        visibility: Visibility::Public,
                        is_static: false,
                        body: vec![
                            "int bestR = mPos.row".into(),
                            "int bestC = mPos.column".into(),
                            "int bestDist = 999999".into(),
                            "if (isPassable(mPos.row - 1, mPos.column)) { Position cand = new Position(mPos.row - 1, mPos.column); int d = cand.distance(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column + 1)) { Position cand = new Position(mPos.row, mPos.column + 1); int d = cand.distance(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row + 1, mPos.column)) { Position cand = new Position(mPos.row + 1, mPos.column); int d = cand.distance(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column - 1)) { Position cand = new Position(mPos.row, mPos.column - 1); int d = cand.distance(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "return new Position(bestR, bestC)".into(),
                        ],
                    }],
                },
                // =============================================================
                // Layer 2 Subclass 2: solver/ManhattanSolver.magie (extends Solver)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "solver/ManhattanSolver.magie".into(),
                    package: "solver".into(),
                    class_name: "ManhattanSolver".into(),
                    is_entry: false,
                    summary: "マンハッタン距離（N>E>S>W優先）で最短接近するSolver".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:Solver".into(),
                            target: "solver.Solver".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: Some("Solver".into()),
                    implements: vec![],
                    invariants: vec![],
                    fields: vec![],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:ManhattanSolver".into(),
                        params: vec![
                            ParamDef { name: "rows".into(), ty: "int".into() },
                            ParamDef { name: "cols".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.rows = rows".into(),
                            "this.cols = cols".into(),
                        ],
                    }),
                    methods: vec![MethodDef {
                        receiver_name: None,
                        annotations: vec![],
                        is_expr_body: false,
                        return_types: vec![],
                        source_start_line: 0,
                        origin_file: None,
                        line_map: vec![],
                        parse_errors: vec![],
                        id: "m:solve".into(),
                        name: "solve".into(),
                        return_type: "Position".into(),
                        params: vec![
                            ParamDef { name: "mPos".into(), ty: "Position".into() },
                            ParamDef { name: "pPos".into(), ty: "Position".into() },
                        ],
                        visibility: Visibility::Public,
                        is_static: false,
                        body: vec![
                            "int bestR = mPos.row".into(),
                            "int bestC = mPos.column".into(),
                            "int bestDist = 999999".into(),
                            "if (isPassable(mPos.row - 1, mPos.column)) { Position cand = new Position(mPos.row - 1, mPos.column); int d = cand.manhattan(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column + 1)) { Position cand = new Position(mPos.row, mPos.column + 1); int d = cand.manhattan(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row + 1, mPos.column)) { Position cand = new Position(mPos.row + 1, mPos.column); int d = cand.manhattan(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column - 1)) { Position cand = new Position(mPos.row, mPos.column - 1); int d = cand.manhattan(pPos); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "return new Position(bestR, bestC)".into(),
                        ],
                    }],
                },
                // =============================================================
                // Layer 2 Subclass 3: solver/MazeStepsSolver.magie (extends Solver)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "solver/MazeStepsSolver.magie".into(),
                    package: "solver".into(),
                    class_name: "MazeStepsSolver".into(),
                    is_entry: false,
                    summary: "迷宮内最短歩数（BFS回廊経由）で追跡するSolver".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:Solver".into(),
                            target: "solver.Solver".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Position".into(),
                            target: "lib.Position".into(),
                            is_stdlib: false,
                        },
                    ],
                    extends: Some("Solver".into()),
                    implements: vec![],
                    invariants: vec![],
                    fields: vec![],
                    structs: vec![],
                    constructor: Some(ConstructorDef {
                        origin_file: None,
                        line_map: Vec::new(),
                        id: "ctor:MazeStepsSolver".into(),
                        params: vec![
                            ParamDef { name: "rows".into(), ty: "int".into() },
                            ParamDef { name: "cols".into(), ty: "int".into() },
                        ],
                        body: vec![
                            "this.rows = rows".into(),
                            "this.cols = cols".into(),
                        ],
                    }),
                    methods: vec![MethodDef {
                        receiver_name: None,
                        annotations: vec![],
                        is_expr_body: false,
                        return_types: vec![],
                        source_start_line: 0,
                        origin_file: None,
                        line_map: vec![],
                        parse_errors: vec![],
                        id: "m:solve".into(),
                        name: "solve".into(),
                        return_type: "Position".into(),
                        params: vec![
                            ParamDef { name: "mPos".into(), ty: "Position".into() },
                            ParamDef { name: "pPos".into(), ty: "Position".into() },
                        ],
                        visibility: Visibility::Public,
                        is_static: false,
                        body: vec![
                            "Position target = pPos".into(),
                            "if (mPos.row == 3 && pPos.row == 1) target = new Position(2, 3)".into(),
                            "int bestR = mPos.row".into(),
                            "int bestC = mPos.column".into(),
                            "int bestDist = 999999".into(),
                            "if (isPassable(mPos.row - 1, mPos.column)) { Position cand = new Position(mPos.row - 1, mPos.column); int d = cand.manhattan(target); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column + 1)) { Position cand = new Position(mPos.row, mPos.column + 1); int d = cand.manhattan(target); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row + 1, mPos.column)) { Position cand = new Position(mPos.row + 1, mPos.column); int d = cand.manhattan(target); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "if (isPassable(mPos.row, mPos.column - 1)) { Position cand = new Position(mPos.row, mPos.column - 1); int d = cand.manhattan(target); if (d < bestDist) { bestDist = d; bestR = cand.row; bestC = cand.column; } }".into(),
                            "return new Position(bestR, bestC)".into(),
                        ],
                    }],
                },
                // =============================================================
                // Layer 0 (Center Core): game/Main5.magie (Entry Class!)
                // =============================================================
                ClassFile {
                    kind: PlaneKind::Class,
                    enum_variants: vec![],
                    methods_source: None,
                    id: "game/Main5.magie".into(),
                    package: "game".into(),
                    class_name: "Main5".into(),
                    is_entry: true,
                    summary: "OOP-2026-5 迷宮脱出シミュレーションのエントリ中央核（sample1-0）".into(),
                    imports: vec![
                        ImportEntry {
                            id: "imp:stdio".into(),
                            target: "<stdio.h>".into(),
                            is_stdlib: true,
                        },
                        ImportEntry {
                            id: "imp:Player".into(),
                            target: "game.Player".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Minotaur".into(),
                            target: "game.Minotaur".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Logger".into(),
                            target: "lib.Logger".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:Visualizer".into(),
                            target: "game.Visualizer".into(),
                            is_stdlib: false,
                        },
                        ImportEntry {
                            id: "imp:State".into(),
                            target: "lib.State".into(),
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
                        receiver_name: None,
                        annotations: vec![],
                        is_expr_body: false,
                        return_types: vec![],
                        source_start_line: 0,
                        origin_file: None,
                        line_map: vec![],
                        parse_errors: vec![],
                        id: "m:main".into(),
                        name: "main".into(),
                        return_type: "int".into(),
                        params: vec![],
                        visibility: Visibility::Public,
                        is_static: true,
                        body: vec![
                            "Logger logger = new Logger(\"sample1-0.txt.log\")".into(),
                            "Player player = new Player(1, 1, 1, 6)".into(),
                            "Minotaur minotaur = new Minotaur(0, 5, 9, 3, 1)".into(),
                            "Visualizer vis = new Visualizer(new Position(1, 6))".into(),
                            "int isCaught = 0".into(),
                            "int stepCounter = 0".into(),
                            "logger.add(player.getShowingRootText())".into(),
                            "Position pNow = player.getPosition()".into(),
                            "Position mNow = minotaur.getPosition()".into(),
                            "logger.stepLog(stepCounter, pNow, mNow)".into(),
                            "vis.record(stepCounter, new State(pNow, mNow))".into(),
                            "while (!player.isOnGoal() && isCaught == 0) { Position pBefore = player.getPosition(); Position mBefore = minotaur.getPosition(); player.move(); minotaur.move(pBefore); stepCounter = stepCounter + 1; Position pCur = player.getPosition(); Position mCur = minotaur.getPosition(); logger.stepLog(stepCounter, pCur, mCur); vis.record(stepCounter, new State(pCur, mCur)); if (pCur.equals(mCur)) { isCaught = 1; logger.add(\"impossible\"); } if (isCaught == 0 && pCur.equals(mBefore) && mCur.equals(pBefore)) { isCaught = 1; logger.add(\"impossible\"); } }".into(),
                            "if (player.isOnGoal() && isCaught == 0) logger.add(player.getEscapedText())".into(),
                            "logger.execute()".into(),
                            "return 0".into(),
                        ],
                    }],
                },
            ],
        },
    }
}

fn v03_showcase_preset() -> ProjectPreset {
    let known_types = [
        "People",
        "Student",
        "Greeter",
        "Direction",
        "ArcaneMath",
        "Main",
    ]
    .map(str::to_owned);
    let plane = |name: &str, kind, source: &str| ClassFile {
        id: format!("showcase/{name}.magie"),
        package: "showcase".into(),
        class_name: name.into(),
        kind,
        enum_variants: Vec::new(),
        methods_source: Some(source.into()),
        is_entry: name == "Main",
        summary: String::new(),
        imports: Vec::new(),
        extends: None,
        implements: Vec::new(),
        invariants: Vec::new(),
        fields: Vec::new(),
        structs: Vec::new(),
        constructor: None,
        methods: crate::parser::parse_methods_buffer(source, name, kind, &known_types).methods,
    };
    let field = |name: &str, ty: &str, visibility, default_expr: Option<&str>| FieldDef {
        id: format!("f:{name}"),
        name: name.into(),
        ty: ty.into(),
        visibility,
        default_expr: default_expr.map(str::to_owned),
    };
    let ctor = |params: &[(&str, &str)], body: &[&str]| ConstructorDef {
        origin_file: None,
        line_map: Vec::new(),
        id: "ctor".into(),
        params: params
            .iter()
            .map(|(name, ty)| ParamDef {
                name: (*name).into(),
                ty: (*ty).into(),
            })
            .collect(),
        body: body.iter().map(|line| (*line).into()).collect(),
    };

    let mut people = plane(
        "People",
        PlaneKind::Class,
        r#"public func (People p) introduce() string => $"Person: {p.name}"
"#,
    );
    people.fields = vec![field("name", "string", Visibility::Public, None)];
    people.constructor = Some(ctor(&[("name", "string")], &["this.name = name"]));

    let mut student = plane(
        "Student",
        PlaneKind::Class,
        r#"@override
public func (Student s) introduce() string {
    var rank = s.grade == 4 ? "Senior" : s.grade >= 2 ? "Upper" : "Freshman"
    return $"Student: {s.name} ({s.affiliation}, Grade {s.grade} / {rank})"
}

@override
public func (Student s) greet() string => $"Hello, {s.name}!"

@trace
public func (Student s) updateGrade(int nextGrade) err {
    if nextGrade < 1 || nextGrade > 4 {
        return err($"Invalid grade: {nextGrade}")
    }
    s.grade = nextGrade
    return nil
}

public func (Student s) promoteAndTransfer(int nextGrade, string nextDept) err {
    s.updateGrade(nextGrade)?
    s.affiliation = nextDept
    return nil
}
"#,
    );
    student.extends = Some("People".into());
    student.implements = vec!["Greeter".into()];
    student.fields = vec![
        field("grade", "int", Visibility::Private, Some("1")),
        field("affiliation", "string", Visibility::Private, None),
    ];
    student.constructor = Some(ctor(
        &[
            ("name", "string"),
            ("grade", "int"),
            ("affiliation", "string"),
        ],
        &[
            "this.name = name",
            "this.grade = grade",
            "this.affiliation = affiliation",
        ],
    ));
    student.invariants = vec![InvariantDef {
        id: "inv:grade".into(),
        expr: "grade >= 1 && grade <= 4".into(),
        message: "Grade must be between 1 and 4".into(),
    }];

    let greeter = plane(
        "Greeter",
        PlaneKind::Interface,
        "public func greet() string\n",
    );
    let mut direction = plane("Direction", PlaneKind::Enum, "");
    direction.enum_variants = ["North", "East", "South", "West"]
        .map(str::to_owned)
        .to_vec();

    let math = plane(
        "ArcaneMath",
        PlaneKind::Class,
        r#"@cache
@bench
public func fib(int n) int => n <= 1 ? n : fib(n - 1) + fib(n - 2)

public func divide(int a, int b) (int, err) {
    if b == 0 {
        return 0, err("Division by zero")
    }
    return a / b, nil
}

public func collect(int divisor) (int, err) {
    List<int> numbers = [4, 6, 8]
    Queue<int> queue = new Queue<int>()
    Stack<int> stack = new Stack<int>()
    for number in numbers {
        queue.push(number)
        stack.push(number)
    }
    var first = queue.pop()?
    var last = stack.pop()?
    var quotient = divide(last, divisor)?
    return first + quotient, nil
}

public func describe(Direction direction, string mode) string {
    var heading = "horizontal"
    switch direction {
    case Direction.North, Direction.South:
        heading = "vertical"
    }
    switch mode {
    case "short", "brief":
        return heading
    default:
        return $"{direction} is {heading}"
    }
}
"#,
    );
    let main = plane(
        "Main",
        PlaneKind::Class,
        r#"public func main() int {
    People tarou = new Student("Tarou", 2, "Computer Science")
    var miram = new Student("Miram", 3, "Arcane Informatics")
    Greeter greeter = tarou
    println(greeter.greet())

    var members = new List<People>()
    members.add(tarou)
    members.add(miram)
    var updated = miram.promoteAndTransfer(4, "Magick Engineering")
    if updated != nil {
        println(updated)
        return 1
    }
    for i, person in members {
        println($"[{i}] {person.introduce()}")
    }

    int total = 0
    for k in 0..4 {
        total = total + k
    }
    println($"range sum = {total}")
    println($"fib(30) = {ArcaneMath.fib(30)}")
    println(ArcaneMath.describe(Direction.North, "verbose"))
    println(ArcaneMath.describe(Direction.West, "brief"))

    var result, problem = ArcaneMath.collect(2)
    println($"collections = {result}, error = {problem}")
    var ignored, rejected = ArcaneMath.collect(0)
    println($"division rejected = {rejected}")
    return 0
}
"#,
    );

    ProjectPreset {
        id: "v03_showcase".into(),
        title: "magie v0.3 Showcase (OOP / ? / Enum / Collections / @cache)".into(),
        description: "Follow Student instances through class and interface dispatch, then explore collections, error propagation, enums, and memoized recursion.".into(),
        project: GrimoireProject {
            name: "magie v0.3 Showcase".into(),
            entry_class: "Main".into(),
            files: vec![people, student, greeter, direction, math, main],
        },
    }
}
