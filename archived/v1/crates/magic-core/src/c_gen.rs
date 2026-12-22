use crate::ir::{BinOp, ClassDef, Expr, FuncDef, LValue, Program, Stmt, TypeName, UnaryOp};
use std::collections::{HashMap, HashSet};

pub fn generate_c(program: &Program) -> String {
    let mut out = String::new();

    for inc in &program.includes {
        if inc.starts_with('<') || inc.starts_with('"') {
            out.push_str(&format!("#include {}\n", inc));
        } else {
            out.push_str(&format!("#include <{}>\n", inc));
        }
    }
    if !program.includes.is_empty() {
        out.push('\n');
    }

    for note in &program.notes {
        out.push_str(&format!("/* {} */\n", note));
    }
    if !program.notes.is_empty() {
        out.push('\n');
    }

    // Class struct definitions
    for cls in &program.classes {
        out.push_str(&format!("/* @class {} */\n", cls.name));
        out.push_str(&format!("typedef struct {} {{\n", cls.name));
        for fld in &cls.fields {
            out.push_str(&format!("    {};\n", fld.ty.format_decl(&fld.name)));
        }
        out.push_str(&format!("}} {};\n\n", cls.name));
    }

    // Forward declarations for class methods & free functions
    for cls in &program.classes {
        for m in &cls.methods {
            out.push_str(&format!("{};\n", format_method_sig(cls, m)));
        }
    }
    for f in &program.functions {
        if f.name != "main" {
            out.push_str(&format!("{};\n", format_func_sig(f)));
        }
    }
    if !program.classes.is_empty() || program.functions.len() > 1 {
        out.push('\n');
    }

    // Class method bodies
    for cls in &program.classes {
        let field_names: HashSet<String> = cls.fields.iter().map(|f| f.name.clone()).collect();
        for m in &cls.methods {
            out.push_str(&format!("{} {{\n", format_method_sig(cls, m)));
            let mut env = TypeEnv::new(program);
            env.vars
                .insert("self".to_string(), TypeName::Class(cls.name.clone()));
            for f in &cls.fields {
                env.vars.insert(f.name.clone(), f.ty.clone());
            }
            for p in &m.params {
                env.vars.insert(p.name.clone(), p.ty.clone());
            }
            let ctx = EmitCtx {
                current_class: Some(&cls.name),
                class_fields: Some(&field_names),
            };
            emit_stmts(&m.body, 1, &mut env, &ctx, &mut out);
            out.push_str("}\n\n");
        }
    }

    // Free functions (non-main first, then main last)
    let mut ordered: Vec<&FuncDef> = program
        .functions
        .iter()
        .filter(|f| f.name != "main")
        .collect();
    if let Some(main_fn) = program.functions.iter().find(|f| f.name == "main") {
        ordered.push(main_fn);
    }

    for f in ordered {
        out.push_str(&format!("{} {{\n", format_func_sig(f)));
        let mut env = TypeEnv::new(program);
        for p in &f.params {
            env.vars.insert(p.name.clone(), p.ty.clone());
        }
        let ctx = EmitCtx {
            current_class: None,
            class_fields: None,
        };
        emit_stmts(&f.body, 1, &mut env, &ctx, &mut out);
        out.push_str("}\n\n");
    }

    out.trim_end().to_string() + "\n"
}

fn format_func_sig(f: &FuncDef) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| p.ty.format_decl(&p.name))
        .collect();
    format!("{} {}({})", f.return_type.to_c_type(), f.name, params.join(", "))
}

fn format_method_sig(cls: &ClassDef, m: &FuncDef) -> String {
    let mut params = vec![format!("{}* self", cls.name)];
    for p in &m.params {
        params.push(p.ty.format_decl(&p.name));
    }
    format!(
        "{} {}_{}({})",
        m.return_type.to_c_type(),
        cls.name,
        m.name,
        params.join(", ")
    )
}

struct TypeEnv<'a> {
    program: &'a Program,
    vars: HashMap<String, TypeName>,
}

impl<'a> TypeEnv<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            vars: HashMap::new(),
        }
    }

    fn class_def(&self, name: &str) -> Option<&'a ClassDef> {
        self.program.classes.iter().find(|c| c.name == name)
    }

    fn infer_class(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Var { name } => match self.vars.get(name) {
                Some(TypeName::Class(cn)) => Some(cn.clone()),
                _ => None,
            },
            Expr::FieldAccess { object, field } => {
                let cn = self.infer_class(object)?;
                let cls = self.class_def(&cn)?;
                let fld = cls.fields.iter().find(|f| f.name == *field)?;
                match &fld.ty {
                    TypeName::Class(sub) => Some(sub.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

struct EmitCtx<'a> {
    current_class: Option<&'a str>,
    class_fields: Option<&'a HashSet<String>>,
}

fn indent(level: usize) -> String {
    "    ".repeat(level)
}

fn emit_stmts(
    stmts: &[Stmt],
    level: usize,
    env: &mut TypeEnv<'_>,
    ctx: &EmitCtx<'_>,
    out: &mut String,
) {
    for stmt in stmts {
        emit_stmt(stmt, level, env, ctx, out, true);
    }
}

fn emit_stmt(
    stmt: &Stmt,
    level: usize,
    env: &mut TypeEnv<'_>,
    ctx: &EmitCtx<'_>,
    out: &mut String,
    with_semi_and_nl: bool,
) {
    let pad = if with_semi_and_nl {
        indent(level)
    } else {
        String::new()
    };

    match stmt {
        Stmt::VarDecl { name, ty, init, .. } => {
            env.vars.insert(name.clone(), ty.clone());
            let decl = ty.format_decl(name);
            if let Some(e) = init {
                out.push_str(&format!("{}{} = {}", pad, decl, emit_expr(e, env, ctx)));
            } else if let TypeName::Class(cn) = ty {
                if let Some(cls) = env.class_def(cn) {
                    let defaults: Vec<String> = cls
                        .fields
                        .iter()
                        .map(|f| {
                            if let Some(def) = &f.default_init {
                                format!(".{} = {}", f.name, emit_expr(def, env, ctx))
                            } else {
                                format!(".{} = 0", f.name)
                            }
                        })
                        .collect();
                    if defaults.is_empty() {
                        out.push_str(&format!("{}{}", pad, decl));
                    } else {
                        out.push_str(&format!("{}{} = {{ {} }}", pad, decl, defaults.join(", ")));
                    }
                } else {
                    out.push_str(&format!("{}{}", pad, decl));
                }
            } else {
                out.push_str(&format!("{}{}", pad, decl));
            }
            if with_semi_and_nl {
                out.push_str(";\n");
            }
        }
        Stmt::VarDeclGroup { base_ty, vars, .. } => {
            let mut parts = Vec::with_capacity(vars.len());
            for item in vars {
                env.vars.insert(item.name.clone(), item.ty.clone());
                let name_part = match &item.ty {
                    TypeName::Array { len, .. } => format!("{}[{}]", item.name, len),
                    _ => item.name.clone(),
                };
                if let Some(e) = &item.init {
                    parts.push(format!("{} = {}", name_part, emit_expr(e, env, ctx)));
                } else if let TypeName::Class(cn) = &item.ty {
                    if let Some(cls) = env.class_def(cn) {
                        let defaults: Vec<String> = cls
                            .fields
                            .iter()
                            .map(|f| {
                                if let Some(def) = &f.default_init {
                                    format!(".{} = {}", f.name, emit_expr(def, env, ctx))
                                } else {
                                    format!(".{} = 0", f.name)
                                }
                            })
                            .collect();
                        if defaults.is_empty() {
                            parts.push(name_part);
                        } else {
                            parts.push(format!("{} = {{ {} }}", name_part, defaults.join(", ")));
                        }
                    } else {
                        parts.push(name_part);
                    }
                } else {
                    parts.push(name_part);
                }
            }
            out.push_str(&format!("{}{} {}", pad, base_ty.to_c_type(), parts.join(", ")));
            if with_semi_and_nl {
                out.push_str(";\n");
            }
        }
        Stmt::Assign { target, expr, .. } => {
            let lhs = match target {
                LValue::Var { name } => {
                    if let Some(fields) = ctx.class_fields {
                        if fields.contains(name) && name != "self" {
                            format!("self->{}", name)
                        } else {
                            name.clone()
                        }
                    } else {
                        name.clone()
                    }
                }
                LValue::Field { object, field } => {
                    if object == "self" && ctx.current_class.is_some() {
                        format!("self->{}", field)
                    } else {
                        format!("{}.{}", object, field)
                    }
                }
                LValue::Index { array, index } => {
                    format!("{}[{}]", array, emit_expr(index, env, ctx))
                }
            };
            out.push_str(&format!("{}{} = {}", pad, lhs, emit_expr(expr, env, ctx)));
            if with_semi_and_nl {
                out.push_str(";\n");
            }
        }
        Stmt::ExprStmt { expr, .. } => {
            out.push_str(&format!("{}{}", pad, emit_expr(expr, env, ctx)));
            if with_semi_and_nl {
                out.push_str(";\n");
            }
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
            ..
        } => {
            out.push_str(&format!("{}if ({}) {{\n", pad, emit_expr(cond, env, ctx)));
            let mut then_env = TypeEnv {
                program: env.program,
                vars: env.vars.clone(),
            };
            emit_stmts(then_body, level + 1, &mut then_env, ctx, out);
            if else_body.is_empty() {
                out.push_str(&format!("{}}}\n", pad));
            } else {
                out.push_str(&format!("{}}} else {{\n", pad));
                let mut else_env = TypeEnv {
                    program: env.program,
                    vars: env.vars.clone(),
                };
                emit_stmts(else_body, level + 1, &mut else_env, ctx, out);
                out.push_str(&format!("{}}}\n", pad));
            }
        }
        Stmt::While { cond, body, .. } => {
            out.push_str(&format!("{}while ({}) {{\n", pad, emit_expr(cond, env, ctx)));
            let mut body_env = TypeEnv {
                program: env.program,
                vars: env.vars.clone(),
            };
            emit_stmts(body, level + 1, &mut body_env, ctx, out);
            out.push_str(&format!("{}}}\n", pad));
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            let mut loop_env = TypeEnv {
                program: env.program,
                vars: env.vars.clone(),
            };
            let mut init_s = String::new();
            if let Some(i) = init {
                emit_stmt(i, 0, &mut loop_env, ctx, &mut init_s, false);
            }
            let cond_s = cond
                .as_ref()
                .map(|c| emit_expr(c, &loop_env, ctx))
                .unwrap_or_default();
            let mut step_s = String::new();
            if let Some(s) = step {
                emit_stmt(s, 0, &mut loop_env, ctx, &mut step_s, false);
            }
            out.push_str(&format!(
                "{}for ({}; {}; {}) {{\n",
                pad, init_s, cond_s, step_s
            ));
            emit_stmts(body, level + 1, &mut loop_env, ctx, out);
            out.push_str(&format!("{}}}\n", pad));
        }
        Stmt::Return { expr, .. } => {
            if let Some(e) = expr {
                out.push_str(&format!("{}return {}", pad, emit_expr(e, env, ctx)));
            } else {
                out.push_str(&format!("{}return", pad));
            }
            if with_semi_and_nl {
                out.push_str(";\n");
            }
        }
        Stmt::Empty { .. } => {}
        Stmt::MultiStmt { stmts, .. } => {
            for s in stmts {
                emit_stmt(s, level, env, ctx, out, with_semi_and_nl);
            }
        }
    }
}

fn emit_expr(expr: &Expr, env: &TypeEnv<'_>, ctx: &EmitCtx<'_>) -> String {
    match expr {
        Expr::IntLit { value } => value.to_string(),
        Expr::DoubleLit { value } => {
            let s = format!("{}", value);
            if s.contains('.') {
                s
            } else {
                format!("{}.0", s)
            }
        }
        Expr::CharLit { value } => format!("'{}'", value),
        Expr::StrLit { value } => {
            let esc = value
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\t', "\\t")
                .replace('"', "\\\"");
            format!("\"{}\"", esc)
        }
        Expr::Var { name } => {
            if let Some(fields) = ctx.class_fields {
                if fields.contains(name) && name != "self" {
                    return format!("self->{}", name);
                }
            }
            name.clone()
        }
        Expr::FieldAccess { object, field } => {
            if let Expr::Var { name } = object.as_ref() {
                if name == "self" && ctx.current_class.is_some() {
                    return format!("self->{}", field);
                }
            }
            format!("{}.{}", emit_expr(object, env, ctx), field)
        }
        Expr::Index { array, index } => {
            format!(
                "{}[{}]",
                emit_expr(array, env, ctx),
                emit_expr(index, env, ctx)
            )
        }
        Expr::Unary { op, expr } => {
            let sym = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            };
            format!("({}{})", sym, emit_expr(expr, env, ctx))
        }
        Expr::Binary { op, left, right } => {
            format!(
                "({} {} {})",
                emit_expr(left, env, ctx),
                op.as_str(),
                emit_expr(right, env, ctx)
            )
        }
        Expr::Call { name, args } => {
            // Check if calling another method of current class
            if let Some(cn) = ctx.current_class {
                if let Some(cls) = env.class_def(cn) {
                    if cls.methods.iter().any(|m| m.name == *name) {
                        let mut c_args = vec!["self".to_string()];
                        for a in args {
                            c_args.push(emit_expr(a, env, ctx));
                        }
                        return format!("{}_{}({})", cn, name, c_args.join(", "));
                    }
                }
            }
            let c_args: Vec<String> = args.iter().map(|a| emit_expr(a, env, ctx)).collect();
            format!("{}({})", name, c_args.join(", "))
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            let recv_code = emit_expr(receiver, env, ctx);
            let cls_name = env
                .infer_class(receiver)
                .unwrap_or_else(|| "Unknown".to_string());
            let mut c_args = if recv_code == "self" && ctx.current_class.is_some() {
                vec!["self".to_string()]
            } else {
                vec![format!("&{}", recv_code)]
            };
            for a in args {
                c_args.push(emit_expr(a, env, ctx));
            }
            format!("{}_{}({})", cls_name, method, c_args.join(", "))
        }
        Expr::StructInit { fields } => {
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!(".{} = {}", k, emit_expr(v, env, ctx)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
    }
}

#[allow(dead_code)]
fn _keep_binop(_: BinOp) {}
