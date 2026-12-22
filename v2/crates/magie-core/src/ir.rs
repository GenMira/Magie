use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GrimoireProject {
    pub name: String,
    pub entry_class: String,
    pub files: Vec<ClassFile>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlaneKind {
    #[default]
    Class,
    Interface,
    Enum,
}

/// Each plane represents one type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClassFile {
    pub id: String,
    pub package: String,
    pub class_name: String,
    #[serde(default)]
    pub kind: PlaneKind,
    #[serde(default)]
    pub enum_variants: Vec<String>,
    #[serde(default)]
    pub methods_source: Option<String>,
    #[serde(default)]
    pub is_entry: bool,
    #[serde(default)]
    pub summary: String,
    /// Hexagram downward triangle edges: `package` + `import`
    #[serde(default)]
    pub imports: Vec<ImportEntry>,
    /// Hexagram upward triangle edges: `extends` + `implements`
    #[serde(default)]
    pub extends: Option<String>,
    #[serde(default)]
    pub implements: Vec<String>,
    /// Central Main Circle: class identity + invariants (Design by Contract)
    #[serde(default)]
    pub invariants: Vec<InvariantDef>,
    /// Intermediate Ring ("副円"): member fields
    #[serde(default)]
    pub fields: Vec<FieldDef>,
    /// Moon medallions on Intermediate Ring ("副円の月"): nested structs
    #[serde(default)]
    pub structs: Vec<StructDef>,
    /// Spanning Off-Center Circle ("小円"): Constructor
    #[serde(default)]
    pub constructor: Option<ConstructorDef>,
    /// Outermost Ring ("最外円環"): Methods
    #[serde(default)]
    pub methods: Vec<MethodDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportEntry {
    pub id: String,
    /// e.g. "<stdio.h>", "Student", "school.Student"
    pub target: String,
    pub is_stdlib: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InvariantDef {
    pub id: String,
    /// Boolean C/OOP expression checked after constructor & every mutating method, e.g. `grade >= 1 && grade <= 4`
    pub expr: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Private,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldDef {
    pub id: String,
    pub name: String,
    /// "int", "double", "string", "char", or a Class / Struct name
    pub ty: String,
    pub visibility: Visibility,
    #[serde(default)]
    pub default_expr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StructDef {
    pub id: String,
    pub name: String,
    pub members: Vec<StructMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StructMember {
    pub name: String,
    pub ty: String,
    #[serde(default)]
    pub default_expr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParamDef {
    pub name: String,
    pub ty: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConstructorDef {
    pub id: String,
    pub params: Vec<ParamDef>,
    /// Statement lines inscribed along the Constructor circle ("小円")
    pub body: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_file: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_map: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MethodLineError {
    pub line: usize,
    pub body_index: usize,
    pub zone_id: String,
    pub text: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MethodDef {
    pub id: String,
    pub name: String,
    pub return_type: String,
    pub params: Vec<ParamDef>,
    pub visibility: Visibility,
    #[serde(default)]
    pub is_static: bool,
    #[serde(default)]
    pub receiver_name: Option<String>,
    #[serde(default)]
    pub annotations: Vec<String>,
    #[serde(default)]
    pub is_expr_body: bool,
    #[serde(default)]
    pub return_types: Vec<String>,
    #[serde(default)]
    pub source_start_line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_file: Option<String>,
    #[serde(default)]
    pub line_map: Vec<usize>,
    #[serde(default)]
    pub parse_errors: Vec<MethodLineError>,
    /// Statement lines inscribed along the Outermost Ring ("最外円環")
    pub body: Vec<String>,
}

// --- Parsed Statement & Expression AST (used by C99 codegen, rune encoder, checker, interpreter) ---

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Empty,
    VarDecl {
        ty: String,
        vars: Vec<(String, Option<Expr>)>,
    },
    MultiVarDecl {
        ty: String,
        names: Vec<String>,
        values: Vec<Expr>,
    },
    Assign {
        target: LValue,
        expr: Expr,
    },
    ExprStmt(Expr),
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Vec<Stmt>,
    },
    ForRange {
        var: String,
        start: Expr,
        end: Expr,
        inclusive: bool,
        body: Vec<Stmt>,
    },
    ForEach {
        index_var: Option<String>,
        item_var: String,
        iter: Expr,
        body: Vec<Stmt>,
    },
    Switch {
        expr: Expr,
        cases: Vec<(Vec<Expr>, Vec<Stmt>)>,
        default_body: Vec<Stmt>,
    },
    Break,
    Continue,
    Return(Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LValue {
    Var(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Literal(String),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    IntLit(i64),
    DoubleLit(f64),
    StrLit(String),
    BoolLit(bool),
    Nil,
    InterpStr(Vec<InterpPart>),
    ListLit {
        elem_ty: Option<String>,
        items: Vec<Expr>,
    },
    Var(String),
    New {
        class_name: String,
        type_args: Vec<String>,
        args: Vec<Expr>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    TryPropagate(Box<Expr>),
    Call {
        name: String,
        args: Vec<Expr>,
    },
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
}

impl BinOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Neq => "!=",
            BinOp::Lt => "<",
            BinOp::Lte => "<=",
            BinOp::Gt => ">",
            BinOp::Gte => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }

    pub fn glyph_key(&self) -> &'static str {
        match self {
            BinOp::Add => "op.add",
            BinOp::Sub => "op.sub",
            BinOp::Mul => "op.mul",
            BinOp::Div => "op.div",
            BinOp::Mod => "op.mod",
            BinOp::Eq => "op.eq",
            BinOp::Neq => "op.neq",
            BinOp::Lt => "op.lt",
            BinOp::Lte => "op.lte",
            BinOp::Gt => "op.gt",
            BinOp::Gte => "op.gte",
            BinOp::And => "op.and",
            BinOp::Or => "op.or",
        }
    }
}

pub fn map_type_to_c(ty: &str) -> String {
    match ty.trim() {
        "int" => "int".into(),
        "double" | "float" => "double".into(),
        "string" | "String" => "const char*".into(),
        "char" => "char".into(),
        "bool" => "int".into(),
        "err" => "magie_err".into(),
        "void" => "void".into(),
        other => other.to_string(),
    }
}
