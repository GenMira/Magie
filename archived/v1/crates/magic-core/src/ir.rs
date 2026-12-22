use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type PlaceId = String;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ManualOffset {
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Program {
    pub name: String,
    pub includes: Vec<String>,
    pub notes: Vec<String>,
    pub classes: Vec<ClassDef>,
    pub functions: Vec<FuncDef>,
    #[serde(default)]
    pub links: Vec<LinkEdge>,
    #[serde(default)]
    pub placements: HashMap<PlaceId, ManualOffset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClassDef {
    pub id: PlaceId,
    pub name: String,
    pub fields: Vec<FieldDef>,
    pub methods: Vec<FuncDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldDef {
    pub id: PlaceId,
    pub name: String,
    pub ty: TypeName,
    pub default_init: Option<Expr>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FuncDef {
    pub id: PlaceId,
    pub name: String,
    pub return_type: TypeName,
    pub params: Vec<ParamDef>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParamDef {
    pub id: PlaceId,
    pub name: String,
    pub ty: TypeName,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "value")]
pub enum TypeName {
    Int,
    Double,
    Char,
    Void,
    Array { elem: Box<TypeName>, len: usize },
    Class(String),
}

impl TypeName {
    pub fn to_c_type(&self) -> String {
        match self {
            TypeName::Int => "int".to_string(),
            TypeName::Double => "double".to_string(),
            TypeName::Char => "char".to_string(),
            TypeName::Void => "void".to_string(),
            TypeName::Array { elem, .. } => elem.to_c_type(),
            TypeName::Class(name) => name.clone(),
        }
    }

    pub fn format_decl(&self, ident: &str) -> String {
        match self {
            TypeName::Array { elem, len } => format!("{} {}[{}]", elem.to_c_type(), ident, len),
            _ => format!("{} {}", self.to_c_type(), ident),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VarDeclItem {
    pub id: PlaceId,
    pub name: String,
    pub ty: TypeName,
    pub init: Option<Expr>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind")]
pub enum Stmt {
    VarDecl {
        id: PlaceId,
        name: String,
        ty: TypeName,
        init: Option<Expr>,
    },
    /// Multiple variables declared on a single concentric ring: `int a = 1, b = 2, c = 3;`
    VarDeclGroup {
        id: PlaceId,
        base_ty: TypeName,
        vars: Vec<VarDeclItem>,
    },
    Assign {
        id: PlaceId,
        target: LValue,
        expr: Expr,
    },
    ExprStmt {
        id: PlaceId,
        expr: Expr,
    },
    If {
        id: PlaceId,
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        id: PlaceId,
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        id: PlaceId,
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Vec<Stmt>,
    },
    Return {
        id: PlaceId,
        expr: Option<Expr>,
    },
    /// Blank concentric ring slot created by pressing Enter in the ring-line editor.
    Empty {
        id: PlaceId,
    },
    /// Multiple sequential statements packed onto a single concentric ring via `;`.
    MultiStmt {
        id: PlaceId,
        stmts: Vec<Stmt>,
    },
}

impl Stmt {
    pub fn id(&self) -> &str {
        match self {
            Stmt::VarDecl { id, .. }
            | Stmt::VarDeclGroup { id, .. }
            | Stmt::Assign { id, .. }
            | Stmt::ExprStmt { id, .. }
            | Stmt::If { id, .. }
            | Stmt::While { id, .. }
            | Stmt::For { id, .. }
            | Stmt::Return { id, .. }
            | Stmt::Empty { id }
            | Stmt::MultiStmt { id, .. } => id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind")]
pub enum LValue {
    Var { name: String },
    Field { object: String, field: String },
    Index { array: String, index: Box<Expr> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind")]
pub enum Expr {
    IntLit { value: i64 },
    DoubleLit { value: f64 },
    CharLit { value: char },
    StrLit { value: String },
    Var { name: String },
    FieldAccess { object: Box<Expr>, field: String },
    Index { array: Box<Expr>, index: Box<Expr> },
    Unary { op: UnaryOp, expr: Box<Expr> },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call { name: String, args: Vec<Expr> },
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    StructInit {
        fields: Vec<(String, Expr)>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum LinkKind {
    DataRef,
    DataWrite,
    Call,
    MethodCall,
    TypeRef,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct LinkEdge {
    pub id: String,
    pub from: PlaceId,
    pub to: PlaceId,
    pub kind: LinkKind,
    pub label: String,
}

impl Program {
    /// Recomputes the Bigraph `link graph` across place boundaries from the place hierarchy.
    pub fn rebuild_links(&mut self) {
        let mut func_ids: HashMap<String, PlaceId> = HashMap::new();
        for f in &self.functions {
            func_ids.insert(f.name.clone(), f.id.clone());
        }

        let mut class_ids: HashMap<String, PlaceId> = HashMap::new();
        let mut method_ids: HashMap<(String, String), PlaceId> = HashMap::new();
        let mut field_ids: HashMap<(String, String), PlaceId> = HashMap::new();
        for c in &self.classes {
            class_ids.insert(c.name.clone(), c.id.clone());
            for fld in &c.fields {
                field_ids.insert((c.name.clone(), fld.name.clone()), fld.id.clone());
            }
            for m in &c.methods {
                method_ids.insert((c.name.clone(), m.name.clone()), m.id.clone());
            }
        }

        let mut edges: Vec<LinkEdge> = Vec::new();
        let mut seen: HashSet<(String, String, LinkKind, String)> = HashSet::new();

        let mut push_edge = |from: &str, to: &str, kind: LinkKind, label: &str| {
            if from == to {
                return;
            }
            let key = (from.to_string(), to.to_string(), kind, label.to_string());
            if seen.insert(key) {
                edges.push(LinkEdge {
                    id: format!("link:{}", edges.len() + 1),
                    from: from.to_string(),
                    to: to.to_string(),
                    kind,
                    label: label.to_string(),
                });
            }
        };

        let ctx = LinkContext {
            func_ids: &func_ids,
            class_ids: &class_ids,
            method_ids: &method_ids,
            field_ids: &field_ids,
        };

        for f in &self.functions {
            let mut var_scope: HashMap<String, (PlaceId, TypeName)> = HashMap::new();
            for p in &f.params {
                var_scope.insert(p.name.clone(), (p.id.clone(), p.ty.clone()));
                if let TypeName::Class(cn) = &p.ty {
                    if let Some(cid) = class_ids.get(cn) {
                        push_edge(&p.id, cid, LinkKind::TypeRef, cn);
                    }
                }
            }
            collect_stmt_links(&f.body, None, &mut var_scope, &ctx, &mut push_edge);
        }

        for c in &self.classes {
            for m in &c.methods {
                let mut var_scope: HashMap<String, (PlaceId, TypeName)> = HashMap::new();
                var_scope.insert(
                    "self".to_string(),
                    (c.id.clone(), TypeName::Class(c.name.clone())),
                );
                for fld in &c.fields {
                    var_scope.insert(fld.name.clone(), (fld.id.clone(), fld.ty.clone()));
                }
                for p in &m.params {
                    var_scope.insert(p.name.clone(), (p.id.clone(), p.ty.clone()));
                }
                collect_stmt_links(
                    &m.body,
                    Some(&c.name),
                    &mut var_scope,
                    &ctx,
                    &mut push_edge,
                );
            }
        }

        self.links = edges;
    }
}

struct LinkContext<'a> {
    func_ids: &'a HashMap<String, PlaceId>,
    class_ids: &'a HashMap<String, PlaceId>,
    method_ids: &'a HashMap<(String, String), PlaceId>,
    field_ids: &'a HashMap<(String, String), PlaceId>,
}

fn collect_stmt_links<F>(
    stmts: &[Stmt],
    current_class: Option<&str>,
    var_scope: &mut HashMap<String, (PlaceId, TypeName)>,
    ctx: &LinkContext<'_>,
    push_edge: &mut F,
) where
    F: FnMut(&str, &str, LinkKind, &str),
{
    for stmt in stmts {
        match stmt {
            Stmt::VarDecl { id, name, ty, init } => {
                if let TypeName::Class(cn) = ty {
                    if let Some(cid) = ctx.class_ids.get(cn) {
                        push_edge(id, cid, LinkKind::TypeRef, cn);
                    }
                }
                if let Some(e) = init {
                    collect_expr_links(e, id, current_class, var_scope, ctx, push_edge);
                }
                var_scope.insert(name.clone(), (id.clone(), ty.clone()));
            }
            Stmt::VarDeclGroup { vars, .. } => {
                for item in vars {
                    if let TypeName::Class(cn) = &item.ty {
                        if let Some(cid) = ctx.class_ids.get(cn) {
                            push_edge(&item.id, cid, LinkKind::TypeRef, cn);
                        }
                    }
                    if let Some(e) = &item.init {
                        collect_expr_links(e, &item.id, current_class, var_scope, ctx, push_edge);
                    }
                    var_scope.insert(item.name.clone(), (item.id.clone(), item.ty.clone()));
                }
            }
            Stmt::Assign { id, target, expr } => {
                collect_expr_links(expr, id, current_class, var_scope, ctx, push_edge);
                match target {
                    LValue::Var { name } => {
                        if let Some((vid, _)) = var_scope.get(name) {
                            push_edge(id, vid, LinkKind::DataWrite, name);
                        }
                    }
                    LValue::Field { object, field } => {
                        if let Some((vid, ty)) = var_scope.get(object) {
                            push_edge(id, vid, LinkKind::DataWrite, object);
                            if let TypeName::Class(cn) = ty {
                                if let Some(fid) = ctx.field_ids.get(&(cn.clone(), field.clone())) {
                                    push_edge(id, fid, LinkKind::DataWrite, field);
                                }
                            }
                        }
                    }
                    LValue::Index { array, index } => {
                        if let Some((vid, _)) = var_scope.get(array) {
                            push_edge(id, vid, LinkKind::DataWrite, array);
                        }
                        collect_expr_links(index, id, current_class, var_scope, ctx, push_edge);
                    }
                }
            }
            Stmt::ExprStmt { id, expr } => {
                collect_expr_links(expr, id, current_class, var_scope, ctx, push_edge);
            }
            Stmt::If {
                id,
                cond,
                then_body,
                else_body,
            } => {
                collect_expr_links(cond, id, current_class, var_scope, ctx, push_edge);
                let mut then_scope = var_scope.clone();
                collect_stmt_links(then_body, current_class, &mut then_scope, ctx, push_edge);
                let mut else_scope = var_scope.clone();
                collect_stmt_links(else_body, current_class, &mut else_scope, ctx, push_edge);
            }
            Stmt::While { id, cond, body } => {
                collect_expr_links(cond, id, current_class, var_scope, ctx, push_edge);
                let mut body_scope = var_scope.clone();
                collect_stmt_links(body, current_class, &mut body_scope, ctx, push_edge);
            }
            Stmt::For {
                id,
                init,
                cond,
                step,
                body,
            } => {
                let mut loop_scope = var_scope.clone();
                if let Some(init_stmt) = init {
                    collect_stmt_links(
                        std::slice::from_ref(init_stmt.as_ref()),
                        current_class,
                        &mut loop_scope,
                        ctx,
                        push_edge,
                    );
                }
                if let Some(c) = cond {
                    collect_expr_links(c, id, current_class, &loop_scope, ctx, push_edge);
                }
                if let Some(step_stmt) = step {
                    collect_stmt_links(
                        std::slice::from_ref(step_stmt.as_ref()),
                        current_class,
                        &mut loop_scope,
                        ctx,
                        push_edge,
                    );
                }
                collect_stmt_links(body, current_class, &mut loop_scope, ctx, push_edge);
            }
            Stmt::Return { id, expr } => {
                if let Some(e) = expr {
                    collect_expr_links(e, id, current_class, var_scope, ctx, push_edge);
                }
            }
            Stmt::Empty { .. } => {}
            Stmt::MultiStmt { stmts, .. } => {
                collect_stmt_links(stmts, current_class, var_scope, ctx, push_edge);
            }
        }
    }
}

fn collect_expr_links<F>(
    expr: &Expr,
    owner_id: &str,
    current_class: Option<&str>,
    var_scope: &HashMap<String, (PlaceId, TypeName)>,
    ctx: &LinkContext<'_>,
    push_edge: &mut F,
) where
    F: FnMut(&str, &str, LinkKind, &str),
{
    match expr {
        Expr::IntLit { .. }
        | Expr::DoubleLit { .. }
        | Expr::CharLit { .. }
        | Expr::StrLit { .. } => {}
        Expr::Var { name } => {
            if let Some((vid, _)) = var_scope.get(name) {
                push_edge(vid, owner_id, LinkKind::DataRef, name);
            }
        }
        Expr::FieldAccess { object, field } => {
            collect_expr_links(object, owner_id, current_class, var_scope, ctx, push_edge);
            if let Expr::Var { name } = object.as_ref() {
                if let Some((_, TypeName::Class(cn))) = var_scope.get(name) {
                    if let Some(fid) = ctx.field_ids.get(&(cn.clone(), field.clone())) {
                        push_edge(fid, owner_id, LinkKind::DataRef, field);
                    }
                }
            }
        }
        Expr::Index { array, index } => {
            collect_expr_links(array, owner_id, current_class, var_scope, ctx, push_edge);
            collect_expr_links(index, owner_id, current_class, var_scope, ctx, push_edge);
        }
        Expr::Unary { expr, .. } => {
            collect_expr_links(expr, owner_id, current_class, var_scope, ctx, push_edge);
        }
        Expr::Binary { left, right, .. } => {
            collect_expr_links(left, owner_id, current_class, var_scope, ctx, push_edge);
            collect_expr_links(right, owner_id, current_class, var_scope, ctx, push_edge);
        }
        Expr::Call { name, args } => {
            if let Some(fid) = ctx.func_ids.get(name) {
                push_edge(owner_id, fid, LinkKind::Call, name);
            } else if let Some(cn) = current_class {
                if let Some(mid) = ctx.method_ids.get(&(cn.to_string(), name.clone())) {
                    push_edge(owner_id, mid, LinkKind::MethodCall, name);
                }
            }
            for a in args {
                collect_expr_links(a, owner_id, current_class, var_scope, ctx, push_edge);
            }
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            collect_expr_links(receiver, owner_id, current_class, var_scope, ctx, push_edge);
            if let Expr::Var { name } = receiver.as_ref() {
                if let Some((_, TypeName::Class(cn))) = var_scope.get(name) {
                    if let Some(mid) = ctx.method_ids.get(&(cn.clone(), method.clone())) {
                        push_edge(owner_id, mid, LinkKind::MethodCall, method);
                    }
                }
            }
            for a in args {
                collect_expr_links(a, owner_id, current_class, var_scope, ctx, push_edge);
            }
        }
        Expr::StructInit { fields } => {
            for (_, v) in fields {
                collect_expr_links(v, owner_id, current_class, var_scope, ctx, push_edge);
            }
        }
    }
}
