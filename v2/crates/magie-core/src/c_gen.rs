use crate::ir::{
    map_type_to_c, ClassFile, Expr, FieldDef, GrimoireProject, LValue, MethodDef, Stmt, UnaryOp,
};
use crate::parser::{parse_expr_text, parse_stmt_line};
use std::collections::{HashMap, HashSet};

pub fn collect_all_types(project: &GrimoireProject) -> Vec<String> {
    let mut out = Vec::new();
    for f in &project.files {
        out.push(f.class_name.clone());
        for s in &f.structs {
            out.push(s.name.clone());
        }
    }
    out
}

/// Resolves all fields of a class, including inherited parent fields first.
pub fn resolve_all_fields(project: &GrimoireProject, class_name: &str) -> Vec<FieldDef> {
    let mut visited = HashSet::new();
    let mut chain = Vec::new();
    let mut cur = Some(class_name.to_string());
    while let Some(cn) = cur {
        if !visited.insert(cn.clone()) {
            break;
        }
        if let Some(cf) = project.files.iter().find(|f| f.class_name == cn) {
            chain.push(cf);
            cur = cf.extends.clone();
        } else {
            break;
        }
    }
    chain.reverse();
    let mut fields = Vec::new();
    for cf in chain {
        fields.extend(cf.fields.iter().cloned());
    }
    fields
}

/// Resolves which class defines a given method (walking up the `extends` chain).
pub fn resolve_method_owner<'a>(
    project: &'a GrimoireProject,
    class_name: &str,
    method_name: &str,
) -> Option<(&'a ClassFile, &'a MethodDef)> {
    let mut visited = HashSet::new();
    let mut cur = Some(class_name.to_string());
    while let Some(cn) = cur {
        if !visited.insert(cn.clone()) {
            break;
        }
        if let Some(cf) = project.files.iter().find(|f| f.class_name == cn) {
            if let Some(m) = cf.methods.iter().find(|m| m.name == method_name) {
                return Some((cf, m));
            }
            cur = cf.extends.clone();
        } else {
            break;
        }
    }
    None
}

/// Generates a single self-contained C99 source file from all ClassFiles in the GrimoireProject,
/// including nested moon structs, inheritance flattening, constructors, methods, and `assert`-backed invariants!
pub fn generate_project_c(project: &GrimoireProject) -> String {
    let mut out = String::new();
    let known_types = collect_all_types(project);

    // 1. Deduplicated standard includes (+ <assert.h> if any invariant exists)
    let mut std_incs: Vec<String> = vec!["<stdio.h>".into()];
    let has_invariants = project.files.iter().any(|f| !f.invariants.is_empty());
    if has_invariants {
        std_incs.push("<assert.h>".into());
    }
    for f in &project.files {
        for imp in &f.imports {
            if imp.is_stdlib && !std_incs.contains(&imp.target) {
                std_incs.push(imp.target.clone());
            }
        }
    }
    for inc in &std_incs {
        out.push_str(&format!("#include {}\n", inc));
    }
    out.push('\n');

    // Order files so parent classes come before subclasses
    let ordered_files = topo_sort_classes(project);

    // 2. Nested Moon Struct definitions
    for cf in &ordered_files {
        for st in &cf.structs {
            out.push_str(&format!(
                "/* Moon Struct: {}.{} */\ntypedef struct {} {{\n",
                cf.class_name, st.name, st.name
            ));
            for m in &st.members {
                out.push_str(&format!("    {} {};\n", map_type_to_c(&m.ty), m.name));
            }
            out.push_str(&format!("}} {};\n\n", st.name));
        }
    }

    // 3. Class Struct definitions (with inherited fields flattened cleanly)
    for cf in &ordered_files {
        let all_fields = resolve_all_fields(project, &cf.class_name);
        out.push_str(&format!(
            "/* Class Plane: {}.{} */\ntypedef struct {} {{\n",
            cf.package, cf.class_name, cf.class_name
        ));
        if all_fields.is_empty() {
            out.push_str("    int _placeholder;\n");
        } else {
            for fld in &all_fields {
                out.push_str(&format!("    {} {};\n", map_type_to_c(&fld.ty), fld.name));
            }
        }
        out.push_str(&format!("}} {};\n\n", cf.class_name));
    }

    // 4. Forward declarations (invariants, constructors, methods)
    for cf in &ordered_files {
        if !cf.invariants.is_empty() {
            out.push_str(&format!(
                "static void {}__check_invariants(const {}* self);\n",
                cf.class_name, cf.class_name
            ));
        }
        if let Some(ctor) = &cf.constructor {
            let params: Vec<String> = ctor
                .params
                .iter()
                .map(|p| format!("{} {}", map_type_to_c(&p.ty), p.name))
                .collect();
            out.push_str(&format!(
                "{} {}_new({});\n",
                cf.class_name,
                cf.class_name,
                if params.is_empty() {
                    "void".to_string()
                } else {
                    params.join(", ")
                }
            ));
        }
        for m in &cf.methods {
            if cf.is_entry && m.name == "main" {
                continue;
            }
            out.push_str(&format!("{};\n", format_method_sig(cf, m)));
        }
    }
    out.push('\n');

    // 5. Class implementations
    for cf in &ordered_files {
        let all_fields = resolve_all_fields(project, &cf.class_name);
        let field_map: HashMap<String, String> = all_fields
            .iter()
            .map(|f| (f.name.clone(), f.ty.clone()))
            .collect();

        // Invariant checker function (Design by Contract)
        if !cf.invariants.is_empty() {
            out.push_str(&format!(
                "static void {}__check_invariants(const {}* self) {{\n",
                cf.class_name, cf.class_name
            ));
            let env = EmitEnv {
                project,
                current_class: cf,
                field_map: &field_map,
                locals: HashMap::new(),
                known_types: &known_types,
                self_is_ptr: true,
            };
            for inv in &cf.invariants {
                if inv.expr.trim().is_empty() {
                    continue;
                }
                if let Ok(expr) = parse_expr_text(&inv.expr, &known_types) {
                    out.push_str(&format!(
                        "    assert(({}) && \"Invariant failed: {}\");\n",
                        emit_expr(&expr, &env),
                        inv.message.replace('"', "\\\"")
                    ));
                }
            }
            out.push_str("    (void)self;\n}\n\n");
        }

        // Constructor ("小円")
        if let Some(ctor) = &cf.constructor {
            let params: Vec<String> = ctor
                .params
                .iter()
                .map(|p| format!("{} {}", map_type_to_c(&p.ty), p.name))
                .collect();
            out.push_str(&format!(
                "{} {}_new({}) {{\n",
                cf.class_name,
                cf.class_name,
                if params.is_empty() {
                    "void".to_string()
                } else {
                    params.join(", ")
                }
            ));
            out.push_str(&format!("    {} self = {{0}};\n", cf.class_name));
            let mut locals = HashMap::new();
            for p in &ctor.params {
                locals.insert(p.name.clone(), p.ty.clone());
            }
            let mut env = EmitEnv {
                project,
                current_class: cf,
                field_map: &field_map,
                locals,
                known_types: &known_types,
                self_is_ptr: false,
            };
            // Apply field default values first
            for fld in &all_fields {
                if let Some(def) = &fld.default_expr {
                    if let Ok(e) = parse_expr_text(def, &known_types) {
                        out.push_str(&format!("    self.{} = {};\n", fld.name, emit_expr(&e, &env)));
                    }
                }
            }
            for line in &ctor.body {
                if let Ok(stmt) = parse_stmt_line(line, &known_types) {
                    emit_stmt(&stmt, 1, &mut env, false, &mut out);
                }
            }
            if !cf.invariants.is_empty() {
                out.push_str(&format!("    {}__check_invariants(&self);\n", cf.class_name));
            }
            out.push_str("    return self;\n}\n\n");
        }

        // Methods ("最外円環")
        for m in &cf.methods {
            if cf.is_entry && m.name == "main" {
                continue;
            }
            out.push_str(&format!("{} {{\n", format_method_sig(cf, m)));
            let mut locals = HashMap::new();
            for p in &m.params {
                locals.insert(p.name.clone(), p.ty.clone());
            }
            let mut env = EmitEnv {
                project,
                current_class: cf,
                field_map: &field_map,
                locals,
                known_types: &known_types,
                self_is_ptr: !m.is_static,
            };
            let check_inv = !m.is_static && !cf.invariants.is_empty();
            for line in &m.body {
                if let Ok(stmt) = parse_stmt_line(line, &known_types) {
                    emit_stmt(&stmt, 1, &mut env, check_inv, &mut out);
                }
            }
            if check_inv && m.return_type == "void" {
                out.push_str(&format!("    {}__check_invariants(self);\n", cf.class_name));
            }
            out.push_str("}\n\n");
        }
    }

    // 6. Entry point `main()`
    if let Some(entry_cf) = project
        .files
        .iter()
        .find(|f| f.class_name == project.entry_class || f.is_entry)
    {
        if let Some(main_m) = entry_cf.methods.iter().find(|m| m.name == "main") {
            let field_map = HashMap::new();
            let mut env = EmitEnv {
                project,
                current_class: entry_cf,
                field_map: &field_map,
                locals: HashMap::new(),
                known_types: &known_types,
                self_is_ptr: false,
            };
            out.push_str("int main(void) {\n");
            for line in &main_m.body {
                if let Ok(stmt) = parse_stmt_line(line, &known_types) {
                    emit_stmt(&stmt, 1, &mut env, false, &mut out);
                }
            }
            out.push_str("}\n");
        }
    }

    out
}

fn topo_sort_classes<'a>(project: &'a GrimoireProject) -> Vec<&'a ClassFile> {
    let mut out = Vec::new();
    let mut visiting = HashSet::new();
    let mut placed = HashSet::new();
    fn visit<'a>(
        cf: &'a ClassFile,
        project: &'a GrimoireProject,
        visiting: &mut HashSet<String>,
        placed: &mut HashSet<String>,
        out: &mut Vec<&'a ClassFile>,
    ) {
        if placed.contains(&cf.class_name) || !visiting.insert(cf.class_name.clone()) {
            return;
        }
        if let Some(parent_name) = &cf.extends {
            if let Some(parent) = project.files.iter().find(|f| &f.class_name == parent_name) {
                visit(parent, project, visiting, placed, out);
            }
        }
        // Also ensure any class types used as member fields are typedef'd before this class!
        for fld in &cf.fields {
            if let Some(dep) = project.files.iter().find(|f| f.class_name == fld.ty) {
                visit(dep, project, visiting, placed, out);
            }
        }
        visiting.remove(&cf.class_name);
        placed.insert(cf.class_name.clone());
        out.push(cf);
    }
    for cf in &project.files {
        visit(cf, project, &mut visiting, &mut placed, &mut out);
    }
    out
}

fn format_method_sig(cf: &ClassFile, m: &MethodDef) -> String {
    let mut params = Vec::new();
    if !m.is_static {
        params.push(format!("{}* self", cf.class_name));
    }
    for p in &m.params {
        params.push(format!("{} {}", map_type_to_c(&p.ty), p.name));
    }
    format!(
        "{} {}_{}({})",
        map_type_to_c(&m.return_type),
        cf.class_name,
        m.name,
        if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        }
    )
}

struct EmitEnv<'a> {
    project: &'a GrimoireProject,
    current_class: &'a ClassFile,
    field_map: &'a HashMap<String, String>,
    locals: HashMap<String, String>,
    #[allow(dead_code)]
    known_types: &'a [String],
    self_is_ptr: bool,
}

impl<'a> EmitEnv<'a> {
    fn infer_type(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Var(n) => {
                if n == "this" || n == "self" {
                    Some(self.current_class.class_name.clone())
                } else if let Some(t) = self.locals.get(n) {
                    Some(t.clone())
                } else {
                    self.field_map.get(n).cloned()
                }
            }
            Expr::New { class_name, .. } => Some(class_name.clone()),
            Expr::FieldAccess { object, field } => {
                let obj_ty = self.infer_type(object)?;
                let fields = resolve_all_fields(self.project, &obj_ty);
                fields.into_iter().find(|f| f.name == *field).map(|f| f.ty)
            }
            Expr::MethodCall {
                receiver, method, ..
            } => {
                let recv_ty = self.infer_type(receiver)?;
                resolve_method_owner(self.project, &recv_ty, method).map(|(_, m)| m.return_type.clone())
            }
            _ => None,
        }
    }
}

fn emit_stmt(
    stmt: &Stmt,
    indent: usize,
    env: &mut EmitEnv<'_>,
    check_inv_before_return: bool,
    out: &mut String,
) {
    let pad = "    ".repeat(indent);
    match stmt {
        Stmt::Empty => {}
        Stmt::VarDecl { ty, vars } => {
            let c_ty = map_type_to_c(ty);
            let mut parts = Vec::new();
            for (name, init) in vars {
                env.locals.insert(name.clone(), ty.clone());
                if let Some(e) = init {
                    parts.push(format!("{} = {}", name, emit_expr(e, env)));
                } else {
                    parts.push(name.clone());
                }
            }
            out.push_str(&format!("{}{} {};\n", pad, c_ty, parts.join(", ")));
        }
        Stmt::Assign { target, expr } => {
            let lhs = match target {
                LValue::Var(n) => {
                    if !env.locals.contains_key(n) && env.field_map.contains_key(n) {
                        if env.self_is_ptr {
                            format!("self->{}", n)
                        } else {
                            format!("self.{}", n)
                        }
                    } else {
                        n.clone()
                    }
                }
                LValue::Field(obj, field) => {
                    if matches!(obj.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                        if env.self_is_ptr {
                            format!("self->{}", field)
                        } else {
                            format!("self.{}", field)
                        }
                    } else {
                        format!("{}.{}", emit_expr(obj, env), field)
                    }
                }
            };
            out.push_str(&format!("{}{} = {};\n", pad, lhs, emit_expr(expr, env)));
        }
        Stmt::ExprStmt(e) => {
            out.push_str(&format!("{}{};\n", pad, emit_expr(e, env)));
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            out.push_str(&format!("{}if ({}) {{\n", pad, emit_expr(cond, env)));
            for s in then_body {
                emit_stmt(s, indent + 1, env, check_inv_before_return, out);
            }
            if else_body.is_empty() {
                out.push_str(&format!("{}}}\n", pad));
            } else {
                out.push_str(&format!("{}}} else {{\n", pad));
                for s in else_body {
                    emit_stmt(s, indent + 1, env, check_inv_before_return, out);
                }
                out.push_str(&format!("{}}}\n", pad));
            }
        }
        Stmt::While { cond, body } => {
            out.push_str(&format!("{}while ({}) {{\n", pad, emit_expr(cond, env)));
            for s in body {
                emit_stmt(s, indent + 1, env, check_inv_before_return, out);
            }
            out.push_str(&format!("{}}}\n", pad));
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
        } => {
            let mut init_s = String::new();
            if let Some(i) = init {
                emit_stmt(i, 0, env, false, &mut init_s);
                init_s = init_s.trim().trim_end_matches(';').to_string();
            }
            let cond_s = cond
                .as_ref()
                .map(|c| emit_expr(c, env))
                .unwrap_or_default();
            let mut step_s = String::new();
            if let Some(st) = step {
                emit_stmt(st, 0, env, false, &mut step_s);
                step_s = step_s.trim().trim_end_matches(';').to_string();
            }
            out.push_str(&format!("{}for ({}; {}; {}) {{\n", pad, init_s, cond_s, step_s));
            for s in body {
                emit_stmt(s, indent + 1, env, check_inv_before_return, out);
            }
            out.push_str(&format!("{}}}\n", pad));
        }
        Stmt::Return(expr) => {
            if check_inv_before_return {
                out.push_str(&format!(
                    "{}{}__check_invariants(self);\n",
                    pad, env.current_class.class_name
                ));
            }
            if let Some(e) = expr {
                out.push_str(&format!("{}return {};\n", pad, emit_expr(e, env)));
            } else {
                out.push_str(&format!("{}return;\n", pad));
            }
        }
    }
}

fn emit_expr(expr: &Expr, env: &EmitEnv<'_>) -> String {
    match expr {
        Expr::IntLit(v) => v.to_string(),
        Expr::DoubleLit(v) => {
            let s = format!("{}", v);
            if s.contains('.') {
                s
            } else {
                format!("{}.0", s)
            }
        }
        Expr::BoolLit(b) => if *b { "1" } else { "0" }.into(),
        Expr::StrLit(s) => {
            let esc = s
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\t', "\\t")
                .replace('"', "\\\"");
            format!("\"{}\"", esc)
        }
        Expr::Var(n) => {
            if n == "this" || n == "self" {
                return "self".into();
            }
            if !env.locals.contains_key(n) && env.field_map.contains_key(n) {
                if env.self_is_ptr {
                    return format!("self->{}", n);
                }
                return format!("self.{}", n);
            }
            n.clone()
        }
        Expr::New { class_name, args } => {
            let c_args: Vec<String> = args.iter().map(|a| emit_expr(a, env)).collect();
            format!("{}_new({})", class_name, c_args.join(", "))
        }
        Expr::FieldAccess { object, field } => {
            if matches!(object.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                if env.self_is_ptr {
                    format!("self->{}", field)
                } else {
                    format!("self.{}", field)
                }
            } else {
                format!("{}.{}", emit_expr(object, env), field)
            }
        }
        Expr::Unary { op, expr } => {
            let sym = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            };
            format!("({}{})", sym, emit_expr(expr, env))
        }
        Expr::Binary { op, left, right } => {
            format!(
                "({} {} {})",
                emit_expr(left, env),
                op.as_str(),
                emit_expr(right, env)
            )
        }
        Expr::Call { name, args } => {
            let c_args: Vec<String> = args.iter().map(|a| emit_expr(a, env)).collect();
            // Check if calling own method without `this.`
            if let Some((owner, _)) =
                resolve_method_owner(env.project, &env.current_class.class_name, name)
            {
                let mut full = vec![if env.self_is_ptr {
                    format!("({}*)self", owner.class_name)
                } else {
                    format!("({}*)&self", owner.class_name)
                }];
                full.extend(c_args);
                return format!("{}_{}({})", owner.class_name, name, full.join(", "));
            }
            format!("{}({})", name, c_args.join(", "))
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            // Static class method call (e.g. `ErrorStatement.format()`)
            if let Expr::Var(cls_name) = receiver.as_ref() {
                if !env.locals.contains_key(cls_name) && !env.field_map.contains_key(cls_name) {
                    if let Some((owner, mdef)) = resolve_method_owner(env.project, cls_name, method)
                    {
                        if mdef.is_static {
                            let c_args: Vec<String> =
                                args.iter().map(|a| emit_expr(a, env)).collect();
                            return format!("{}_{}({})", owner.class_name, method, c_args.join(", "));
                        }
                    }
                }
            }
            let recv_ty = env
                .infer_type(receiver)
                .unwrap_or_else(|| env.current_class.class_name.clone());
            let owner_name = resolve_method_owner(env.project, &recv_ty, method)
                .map(|(cf, _)| cf.class_name.clone())
                .unwrap_or_else(|| recv_ty.clone());
            let recv_code = emit_expr(receiver, env);
            let self_arg = if recv_code == "self" && env.self_is_ptr {
                if owner_name != recv_ty {
                    format!("({}*)self", owner_name)
                } else {
                    "self".to_string()
                }
            } else if owner_name != recv_ty {
                format!("({}*)&{}", owner_name, recv_code)
            } else {
                format!("&{}", recv_code)
            };
            let mut full = vec![self_arg];
            for a in args {
                full.push(emit_expr(a, env));
            }
            format!("{}_{}({})", owner_name, method, full.join(", "))
        }
    }
}
