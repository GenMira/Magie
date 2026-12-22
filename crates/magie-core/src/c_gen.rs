use crate::backend::*;
use crate::ir::{
    map_type_to_c, BinOp, ClassFile, Expr, FieldDef, GrimoireProject, InterpPart, LValue,
    MethodDef, ParamDef, PlaneKind, Stmt, UnaryOp,
};
use crate::parser::parse_expr_text;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

pub fn collect_all_types(project: &GrimoireProject) -> Vec<String> {
    project
        .files
        .iter()
        .flat_map(|file| {
            std::iter::once(file.class_name.clone())
                .chain(file.structs.iter().map(|s| s.name.clone()))
        })
        .collect()
}

pub fn resolve_all_fields(project: &GrimoireProject, class_name: &str) -> Vec<FieldDef> {
    lineage(project, class_name)
        .into_iter()
        .rev()
        .flat_map(|file| file.fields.iter().cloned())
        .collect()
}

pub fn resolve_method_owner<'a>(
    project: &'a GrimoireProject,
    class_name: &str,
    name: &str,
) -> Option<(&'a ClassFile, &'a MethodDef)> {
    method(project, class_name, name)
}

const PRELUDE: &str = r#"
typedef const char* magie_err;

static void* magie_alloc(size_t size) {
    void* ptr = calloc(1, size);
    if (ptr == NULL) abort();
    return ptr;
}

static const char* magie_text(const char* value) { return value ? value : "nil"; }

static int magie_string_eq(const char* a, const char* b) {
    return a == b || (a != NULL && b != NULL && strcmp(a, b) == 0);
}

/* Ring slots are scratch space. Keep a stable copy for values that escape the expression. */
static const char* magie_format(const char* fmt, ...) {
    static char ring[32][1024];
    static unsigned next;
    char* slot = ring[next++ % 32];
    va_list args, saved;
    va_start(args, fmt);
    va_copy(saved, args);
    int len = vsnprintf(slot, sizeof ring[0], fmt, args);
    va_end(args);
    if (len < 0) abort();
    size_t size = (size_t)len + 1;
    char* result = magie_alloc(size);
    if (size <= sizeof ring[0]) memcpy(result, slot, size);
    else vsnprintf(result, size, fmt, saved);
    va_end(saved);
    return result;
}

static const char* magie_double(double value) {
    return isnan(value) ? "nan" : magie_format("%g", value);
}

static int magie_printf(const char* fmt, ...) {
    va_list args;
    va_start(args, fmt);
    int count = vprintf(fmt, args);
    va_end(args);
    return count;
}
"#;

fn mangle(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' => out.push(ch),
            '_' => out.push_str("__"),
            _ => write!(out, "_{:x}_", ch as u32).unwrap(),
        }
    }
    out
}

fn c_type(name: &str) -> String {
    if tuple(name).is_some() {
        return format!("magie_Ret_{}", mangle(name));
    }
    if collection(name).is_some() {
        return format!("magie_{}", mangle(name));
    }
    if name == "nil" {
        return "magie_err".into();
    }
    map_type_to_c(name)
}

fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '?' => out.push_str("\\?"),
            '\0'..='\u{1f}' | '\u{7f}' => write!(out, "\\{:03o}", ch as u32).unwrap(),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn variable(name: &str) -> String {
    format!("v_{}", mangle(name))
}
fn field(name: &str) -> String {
    format!("f_{}", mangle(name))
}
fn implementation(owner: &str, name: &str) -> String {
    format!("{owner}_{}", mangle(name))
}

fn params(args: &[ParamDef]) -> impl Iterator<Item = String> + '_ {
    args.iter()
        .map(|p| format!("{} {}", c_type(&ty(&p.ty)), variable(&p.name)))
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join(", ")
}

fn signature(args: impl IntoIterator<Item = String>) -> String {
    let args = list(args);
    if args.is_empty() {
        "void".into()
    } else {
        args
    }
}

fn call_args(first: &str, args: &[ParamDef]) -> String {
    list(std::iter::once(first.into()).chain(args.iter().map(|p| variable(&p.name))))
}

fn select(project: &GrimoireProject, recv: &str, member: &str) -> String {
    let owner = lineage(project, recv)
        .iter()
        .rev()
        .find(|file| {
            file.methods
                .iter()
                .any(|m| m.name == member && !m.is_static)
        })
        .map_or(recv, |file| &file.class_name);
    format!("slot_{owner}_{}", mangle(member))
}

fn vtable_slots<'a>(
    project: &'a GrimoireProject,
    base: &str,
) -> Vec<(&'a ClassFile, &'a MethodDef)> {
    project
        .files
        .iter()
        .filter(|file| root(project, &file.class_name) == Some(base))
        .flat_map(|file| {
            file.methods
                .iter()
                .filter(|m| !m.is_static)
                .filter_map(move |m| {
                    let inherits =
                        lineage(project, &file.class_name)
                            .into_iter()
                            .skip(1)
                            .any(|ancestor| {
                                ancestor
                                    .methods
                                    .iter()
                                    .any(|other| other.name == m.name && !other.is_static)
                            });
                    (!inherits).then_some((file, m))
                })
        })
        .collect()
}

fn is_interface(project: &GrimoireProject, name: &str) -> bool {
    class(project, name).is_some_and(|file| file.kind == PlaneKind::Interface)
}

fn is_record(project: &GrimoireProject, name: &str) -> bool {
    (class(project, name).is_some_and(|file| file.kind == PlaneKind::Class)
        && root(project, name).is_none())
        || project
            .files
            .iter()
            .any(|file| file.structs.iter().any(|record| record.name == name))
}

fn equal(project: &GrimoireProject, left: &str, a: &str, right: &str, b: &str) -> String {
    if matches!(left, "string" | "err") || matches!(right, "string" | "err") {
        format!("magie_string_eq({a}, {b})")
    } else if is_interface(project, left)
        || is_interface(project, right)
        || root(project, left).is_some()
        || root(project, right).is_some()
        || collection(left).is_some()
        || collection(right).is_some()
    {
        let ptr = |name, value| {
            if is_interface(project, name) {
                format!("({value}).data")
            } else {
                format!("(const void*)({value})")
            }
        };
        format!("{} == {}", ptr(left, a), ptr(right, b))
    } else if is_record(project, left) {
        format!("{left}__equal({a}, {b})")
    } else {
        format!("{a} == {b}")
    }
}

#[derive(Default)]
struct Types {
    collections: BTreeSet<String>,
    tuples: BTreeSet<String>,
}

impl Types {
    fn register(&mut self, name: &str) {
        if let Some((_, elem)) = collection(name) {
            if self.collections.insert(name.into()) {
                self.register(elem);
                self.register(&format!("({elem},err)"));
            }
        }
        if let Some(parts) = tuple(name) {
            if self.tuples.insert(name.into()) {
                for part in parts {
                    self.register(part);
                }
            }
        }
    }
}

// Lower expressions to temporaries and statements so C evaluates receivers, arguments,
// and propagation in source order. Only the selected short-circuit or ternary branch runs.
struct Function<'a, 'b> {
    scope: Scope<'a>,
    known: &'b [String],
    types: &'b mut Types,
    code: String,
    indent: usize,
    counter: usize,
    ret: String,
    return_label: bool,
    breaks: Vec<String>,
    continues: Vec<String>,
}

impl<'a, 'b> Function<'a, 'b> {
    fn new(
        project: &'a GrimoireProject,
        file: &'a ClassFile,
        receiver: bool,
        alias: Option<&'a str>,
        known: &'b [String],
        types: &'b mut Types,
    ) -> Self {
        Self {
            scope: Scope::new(project, file, receiver, alias),
            known,
            types,
            code: String::new(),
            indent: 1,
            counter: 0,
            ret: "void".into(),
            return_label: false,
            breaks: Vec::new(),
            continues: Vec::new(),
        }
    }

    fn line(&mut self, code: impl AsRef<str>) {
        writeln!(self.code, "{}{}", "    ".repeat(self.indent), code.as_ref()).unwrap();
    }

    fn temp(&mut self) -> String {
        self.counter += 1;
        format!("mg_{}", self.counter)
    }

    fn declare(&mut self, name: &str, init: &str) -> String {
        self.types.register(name);
        let temp = self.temp();
        self.line(format!("{} {temp} = {init};", c_type(name)));
        temp
    }

    fn bind(&mut self, name: &str, ty: &str, value: &str) {
        self.types.register(ty);
        self.line(format!("{} {} = {value};", c_type(ty), variable(name)));
        self.scope.locals.insert(name.into(), ty.into());
    }

    fn project(&self) -> &'a GrimoireProject {
        self.scope.project
    }

    fn parse(&mut self, body: &[String]) {
        match statements(body, self.known) {
            Ok(body) => self.statements(&body),
            Err(error) => self.line(format!("#error {}", string(&error))),
        }
    }

    fn block(&mut self, body: impl FnOnce(&mut Self)) {
        let locals = self.scope.locals.clone();
        self.indent += 1;
        body(self);
        self.indent -= 1;
        self.scope.locals = locals;
    }

    fn statements(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.stmt(stmt);
        }
    }

    fn zero(name: &str) -> String {
        format!("({}){{0}}", c_type(name))
    }

    fn init_record(&mut self, name: &str, place: &str) {
        let Some(record) = self
            .project()
            .files
            .iter()
            .flat_map(|file| &file.structs)
            .find(|record| record.name == name)
        else {
            return;
        };
        for member in &record.members {
            let member_ty = ty(&member.ty);
            let member_place = format!("({place}).{}", field(&member.name));
            if let Some(expr) = member
                .default_expr
                .as_ref()
                .and_then(|source| parse_expr_text(source, self.known).ok())
            {
                let value = self.value_as(&expr, &member_ty);
                self.line(format!("{member_place} = {value};"));
            } else {
                self.init_record(&member_ty, &member_place);
            }
        }
    }

    fn var(&self, name: &str) -> String {
        if self.scope.is_self(name) {
            return if root(self.project(), &self.scope.file.class_name).is_some() {
                "self".into()
            } else {
                "(*self)".into()
            };
        }
        if self.scope.locals.contains_key(name) || !self.scope.has_self {
            variable(name)
        } else {
            let class = &self.scope.file.class_name;
            let self_value = if root(self.project(), class).is_some() {
                "self"
            } else {
                "(*self)"
            };
            self.member(class, self_value, name)
        }
    }

    fn member(&self, name: &str, object: &str, member: &str) -> String {
        if root(self.project(), name).is_some() {
            let levels = lineage(self.project(), name)
                .iter()
                .position(|file| file.fields.iter().any(|f| f.name == member))
                .unwrap_or(0);
            format!("({object})->{}{}", "_base.".repeat(levels), field(member))
        } else {
            format!("({object}).{}", field(member))
        }
    }

    fn truth(&self, name: &str, value: &str) -> String {
        if is_interface(self.project(), name) {
            format!("({value}).data != NULL")
        } else if is_record(self.project(), name) {
            format!("((void)({value}), 1)")
        } else {
            format!("!!({value})")
        }
    }

    fn convert(&self, code: &str, from: &str, to: &str) -> String {
        if from == to || to == "void" {
            return code.into();
        }
        if to == "bool" {
            return self.truth(from, code);
        }
        if from == "nil" && is_interface(self.project(), to) {
            return Self::zero(to);
        }
        if is_interface(self.project(), to) && !is_interface(self.project(), from) {
            return format!("{from}__as_{to}({code})");
        }
        if root(self.project(), to).is_some() || matches!(to, "int" | "char" | "double") {
            return format!("({})({code})", c_type(to));
        }
        code.into()
    }

    fn value_as(&mut self, expr: &Expr, expected: &str) -> String {
        let actual = self.scope.expr_type(expr, Some(expected));
        let code = self.expr(expr, Some(expected));
        self.convert(&code, &actual, expected)
    }

    fn capture(&mut self, expr: &Expr, expected: Option<&str>) -> (String, String) {
        let name = expected.map_or_else(|| self.scope.expr_type(expr, None), str::to_owned);
        let code = self.value_as(expr, &name);
        if name == "void" {
            self.line(format!("(void)({code});"));
            return (name, "((void)0)".into());
        }
        let temp = self.declare(&name, &code);
        (name, temp)
    }

    fn format_value(&self, name: &str, value: &str, fmt: &mut String, args: &mut Vec<String>) {
        match name {
            "void" => fmt.push_str("void"),
            "int" | "char" => {
                fmt.push_str("%lld");
                args.push(format!("(long long)({value})"));
            }
            "double" => {
                fmt.push_str("%s");
                args.push(format!("magie_double({value})"));
            }
            "bool" => {
                fmt.push_str("%s");
                args.push(format!("({value}) ? \"true\" : \"false\""));
            }
            "string" | "err" | "nil" => {
                fmt.push_str("%s");
                args.push(format!("magie_text({value})"));
            }
            _ if tuple(name).is_some() => {
                fmt.push('(');
                for (i, part) in tuple(name).unwrap().iter().enumerate() {
                    if i > 0 {
                        fmt.push_str(", ");
                    }
                    self.format_value(part, &format!("({value}).v{i}"), fmt, args);
                }
                fmt.push(')');
            }
            _ if class(self.project(), name).is_some_and(|file| file.kind == PlaneKind::Enum) => {
                fmt.push_str("%s");
                args.push(format!("{name}_to_string({value})"));
            }
            _ => {
                fmt.push_str("%s");
                args.push(format!("((void)({value}), \"<object>\")"));
            }
        }
    }

    fn format_call(function: &str, fmt: &str, args: Vec<String>) -> String {
        format!(
            "{function}({})",
            list(std::iter::once(string(fmt)).chain(args))
        )
    }

    fn method_call(
        &mut self,
        recv: &str,
        receiver: Option<&Expr>,
        member: &str,
        args: &[Expr],
    ) -> String {
        if let Some((_, types)) = collection_method(recv, member) {
            let (_, handle) = self.capture(receiver.unwrap(), None);
            let args = self.arguments(args, types.iter().map(String::as_str));
            return format!(
                "{}_{member}({})",
                c_type(recv),
                list(std::iter::once(handle).chain(args))
            );
        }
        let Some((owner, target)) = method(self.project(), recv, member) else {
            return format!("magie_unknown_method_{}()", mangle(member));
        };
        let owner = &owner.class_name;
        let (callee, first) = if target.is_static {
            (implementation(owner, member), None)
        } else {
            let raw = if let Some(receiver) = receiver {
                self.expr(receiver, None)
            } else {
                self.var("this")
            };
            if let Some(base) = root(self.project(), recv) {
                let handle = self.declare(recv, &raw);
                let base_value = format!("(({base}){handle})");
                let slot = select(self.project(), recv, member);
                (format!("{base_value}->_vtbl->{slot}"), Some(base_value))
            } else if is_interface(self.project(), recv) {
                let handle = self.declare(recv, &raw);
                (
                    format!("{handle}.vtbl->{}", field(member)),
                    Some(format!("{handle}.data")),
                )
            } else {
                let ptr = self.temp();
                self.line(format!("{owner}* {ptr} = &({raw});"));
                (implementation(owner, member), Some(ptr))
            }
        };
        let types = target.params.iter().map(|p| ty(&p.ty)).collect::<Vec<_>>();
        let args = self.arguments(args, types.iter().map(String::as_str));
        format!("{callee}({})", list(first.into_iter().chain(args)))
    }

    fn arguments<'t>(
        &mut self,
        expressions: &[Expr],
        types: impl Iterator<Item = &'t str>,
    ) -> Vec<String> {
        let types = types.collect::<Vec<_>>();
        expressions
            .iter()
            .enumerate()
            .map(|(i, expr)| self.capture(expr, types.get(i).copied()).1)
            .collect()
    }

    fn expr(&mut self, expr: &Expr, expected: Option<&str>) -> String {
        match expr {
            Expr::IntLit(i) => i.to_string(),
            Expr::DoubleLit(d) => format!("{d:.17e}"),
            Expr::BoolLit(b) => i32::from(*b).to_string(),
            Expr::StrLit(s) => string(s),
            Expr::Nil => "NULL".into(),
            Expr::Var(name) => self.var(name),
            Expr::InterpStr(parts) => {
                let mut fmt = String::new();
                let mut args = Vec::new();
                for part in parts {
                    match part {
                        InterpPart::Literal(text) => fmt.push_str(&text.replace('%', "%%")),
                        InterpPart::Expr(expr) => {
                            let (ty, value) = self.capture(expr, None);
                            self.format_value(&ty, &value, &mut fmt, &mut args);
                        }
                    }
                }
                Self::format_call("magie_format", &fmt, args)
            }
            Expr::New { args, .. } => {
                let name = self.scope.expr_type(expr, None);
                self.types.register(&name);
                let call = if collection(&name).is_some() {
                    format!("{}_new()", c_type(&name))
                } else {
                    let types = class(self.project(), &name)
                        .and_then(|file| file.constructor.as_ref())
                        .map(|ctor| ctor.params.iter().map(|p| ty(&p.ty)).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let args = self.arguments(args, types.iter().map(String::as_str));
                    format!("{name}_new({})", args.join(", "))
                };
                self.declare(&name, &call)
            }
            Expr::ListLit { items, .. } => {
                let name = self.scope.expr_type(expr, expected);
                let (_, elem) = collection(&name).unwrap();
                let handle = self.declare(&name, &format!("{}_new()", c_type(&name)));
                for item in items {
                    let (_, value) = self.capture(item, Some(elem));
                    self.line(format!("{}_add({handle}, {value});", c_type(&name)));
                }
                handle
            }
            Expr::FieldAccess { object, field } => {
                let name = self.scope.expr_type(object, None);
                if class(self.project(), &name).is_some_and(|f| f.kind == PlaneKind::Enum) {
                    format!("{name}_{}", mangle(field))
                } else {
                    let value = self.expr(object, None);
                    self.member(&name, &value, field)
                }
            }
            Expr::Index { object, index } => {
                let (name, handle) = self.capture(object, None);
                let (_, index) = self.capture(index, Some("int"));
                let elem = collection(&name).unwrap().1;
                self.declare(elem, &format!("{}_get({handle}, {index})", c_type(&name)))
            }
            Expr::Unary { op, expr } => {
                let name = self.scope.expr_type(expr, None);
                let value = self.expr(expr, None);
                match op {
                    UnaryOp::Neg => format!("(-({value}))"),
                    UnaryOp::Not => format!("!({})", self.truth(&name, &value)),
                }
            }
            Expr::Binary { op, left, right } => {
                let (left_ty, a) = self.capture(left, None);
                if matches!(op, BinOp::And | BinOp::Or) {
                    let result = self.declare("bool", &self.truth(&left_ty, &a));
                    let guard = if *op == BinOp::And {
                        result.clone()
                    } else {
                        format!("!{result}")
                    };
                    self.line(format!("if ({guard}) {{"));
                    self.block(|f| {
                        let (right_ty, b) = f.capture(right, None);
                        f.line(format!("{result} = {};", f.truth(&right_ty, &b)));
                    });
                    self.line("}");
                    return result;
                }
                let (right_ty, b) = self.capture(right, None);
                match op {
                    BinOp::Eq => equal(self.project(), &left_ty, &a, &right_ty, &b),
                    BinOp::Neq => {
                        format!("!({})", equal(self.project(), &left_ty, &a, &right_ty, &b))
                    }
                    BinOp::Mod if left_ty == "double" || right_ty == "double" => {
                        format!("fmod({a}, {b})")
                    }
                    _ => format!("({a} {} {b})", op.as_str()),
                }
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let name = self.scope.expr_type(expr, expected);
                let (cond_ty, check) = self.capture(cond, None);
                let result = if name == "void" {
                    String::new()
                } else {
                    self.declare(&name, &Self::zero(&name))
                };
                self.line(format!("if ({}) {{", self.truth(&cond_ty, &check)));
                for (i, branch) in [then_expr, else_expr].into_iter().enumerate() {
                    if i > 0 {
                        self.line("} else {");
                    }
                    self.block(|f| {
                        let value = f.value_as(branch, &name);
                        if name == "void" {
                            f.line(format!("(void)({value});"));
                        } else {
                            f.line(format!("{result} = {value};"));
                        }
                    });
                }
                self.line("}");
                if name == "void" {
                    "((void)0)".into()
                } else {
                    result
                }
            }
            Expr::TryPropagate(inner) => {
                let (name, value) = self.capture(inner, None);
                let error = tuple(&name).map_or_else(
                    || value.clone(),
                    |parts| format!("{value}.v{}", parts.len() - 1),
                );
                self.line(format!("if ({error} != NULL) {{"));
                self.indent += 1;
                match error_slot(&self.ret) {
                    Some(None) => self.line(format!("mg_result = {error};")),
                    Some(Some(index)) => self.line(format!(
                        "mg_result = ({}){{ .v{index} = {error} }};",
                        c_type(&self.ret)
                    )),
                    None => self.line("abort();"),
                }
                if self.return_label {
                    self.line("goto mg_return;");
                }
                self.indent -= 1;
                self.line("}");
                if tuple(&name).is_some() {
                    format!("{value}.v0")
                } else {
                    "((void)0)".into()
                }
            }
            Expr::Call { name, args } => {
                let call = match name.as_str() {
                    "err" => return self.value_as(&args[0], "string"),
                    "println" => {
                        let (ty, value) = self.capture(&args[0], None);
                        let mut fmt = String::new();
                        let mut args = Vec::new();
                        self.format_value(&ty, &value, &mut fmt, &mut args);
                        fmt.push('\n');
                        Self::format_call("printf", &fmt, args)
                    }
                    "printf" => format!(
                        "magie_printf({})",
                        self.arguments(args, std::iter::empty()).join(", ")
                    ),
                    _ => {
                        let recv = self.scope.file.class_name.clone();
                        self.method_call(&recv, None, name, args)
                    }
                };
                let ty = self.scope.expr_type(expr, None);
                if ty == "void" {
                    call
                } else {
                    self.declare(&ty, &call)
                }
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                let recv = self.scope.expr_type(receiver, None);
                let call = self.method_call(&recv, Some(receiver), method, args);
                let ty = self.scope.expr_type(expr, None);
                if ty == "void" {
                    call
                } else {
                    self.declare(&ty, &call)
                }
            }
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Empty => {}
            Stmt::VarDecl { ty: declared, vars } => {
                for (name, init) in vars {
                    let ty = if declared == "var" {
                        init.as_ref()
                            .map_or_else(|| "int".into(), |expr| self.scope.expr_type(expr, None))
                    } else {
                        ty(declared)
                    };
                    // Materialize the initializer before introducing its name, which can shadow an outer local.
                    let value = init
                        .as_ref()
                        .map_or_else(|| Self::zero(&ty), |expr| self.capture(expr, Some(&ty)).1);
                    self.bind(name, &ty, &value);
                    if init.is_none() {
                        self.init_record(&ty, &variable(name));
                    }
                }
            }
            Stmt::MultiVarDecl {
                ty: declared,
                names,
                values,
            } => {
                let first = values.first().map(|expr| self.scope.expr_type(expr, None));
                if let Some(parts) = first
                    .as_deref()
                    .and_then(tuple)
                    .filter(|_| values.len() == 1)
                {
                    let (_, tmp) = self.capture(&values[0], None);
                    for (i, (name, part)) in names.iter().zip(parts).enumerate() {
                        self.bind(name, part, &format!("{tmp}.v{i}"));
                    }
                } else {
                    let expected = (declared != "var").then(|| ty(declared));
                    let values = values
                        .iter()
                        .map(|value| self.capture(value, expected.as_deref()))
                        .collect::<Vec<_>>();
                    for (name, (ty, value)) in names.iter().zip(values) {
                        self.bind(name, &ty, &value);
                    }
                }
            }
            Stmt::Assign { target, expr } => match target {
                LValue::Var(name) => {
                    let ty = self
                        .scope
                        .var_type(name)
                        .unwrap_or_else(|| self.scope.expr_type(expr, None));
                    let value = self.value_as(expr, &ty);
                    self.line(format!("{} = {value};", self.var(name)));
                }
                LValue::Field(object, field) => {
                    let name = self.scope.expr_type(object, None);
                    let recv = self.expr(object, None);
                    let place = self.member(&name, &recv, field);
                    let expected =
                        field_type(self.project(), &name, field).unwrap_or_else(|| "int".into());
                    let slot = self.temp();
                    self.line(format!("{}* {slot} = &({place});", c_type(&expected)));
                    let value = self.value_as(expr, &expected);
                    self.line(format!("*{slot} = {value};"));
                }
                LValue::Index(object, index) => {
                    let (name, handle) = self.capture(object, None);
                    let (_, index) = self.capture(index, Some("int"));
                    let elem = collection(&name).unwrap().1;
                    let (_, value) = self.capture(expr, Some(elem));
                    self.line(format!(
                        "{}_set({handle}, {index}, {value});",
                        c_type(&name)
                    ));
                }
            },
            Stmt::ExprStmt(expr) => {
                let result = self.expr(expr, None);
                self.line(format!("(void)({result});"));
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let (name, cond) = self.capture(cond, None);
                self.line(format!("if ({}) {{", self.truth(&name, &cond)));
                self.block(|f| f.statements(then_body));
                if !else_body.is_empty() {
                    self.line("} else {");
                    self.block(|f| f.statements(else_body));
                }
                self.line("}");
            }
            Stmt::While { cond, body } => self.for_loop(None, Some(cond), None, body),
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => self.for_loop(init.as_deref(), cond.as_ref(), step.as_deref(), body),
            Stmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
            } => {
                let (_, start) = self.capture(start, Some("int"));
                let (_, end) = self.capture(end, Some("int"));
                let counter = self.temp();
                let compare = if *inclusive { "<=" } else { "<" };
                self.line(format!("for (long long {counter} = {start}; {counter} {compare} {end}; ++{counter}) {{"));
                self.loop_block(|f| {
                    f.bind(var, "int", &counter);
                    f.statements(body);
                });
            }
            Stmt::ForEach {
                index_var,
                item_var,
                iter,
                body,
            } => {
                let (name, handle) = self.capture(iter, None);
                let elem = collection(&name).unwrap().1;
                let collection = c_type(&name);
                let index = self.temp();
                self.line(format!(
                    "for (int {index} = 0; {index} < {collection}_len({handle}); ++{index}) {{"
                ));
                self.loop_block(|f| {
                    if let Some(var) = index_var {
                        f.bind(var, "int", &index);
                    }
                    f.bind(
                        item_var,
                        elem,
                        &format!("{collection}_get({handle}, {index})"),
                    );
                    f.statements(body);
                });
            }
            Stmt::Switch {
                expr,
                cases,
                default_body,
            } => {
                let (name, value) = self.capture(expr, None);
                let end = self.temp();
                self.breaks.push(format!("goto {end}"));
                for (labels, body) in cases {
                    let case = self.temp();
                    let next = self.temp();
                    for label in labels {
                        let (label_ty, label) = self.capture(label, None);
                        self.line(format!(
                            "if ({}) goto {case};",
                            equal(self.project(), &name, &value, &label_ty, &label)
                        ));
                    }
                    self.line(format!("goto {next};"));
                    self.line(format!("{case}: {{"));
                    self.block(|f| f.statements(body));
                    self.line("}");
                    self.line(format!("goto {end};"));
                    self.line(format!("{next}: ;"));
                }
                self.line("{");
                self.block(|f| f.statements(default_body));
                self.line("}");
                self.line(format!("{end}: ;"));
                self.breaks.pop();
            }
            Stmt::Break => self.line(format!(
                "{};",
                self.breaks.last().map_or("break", String::as_str)
            )),
            Stmt::Continue => self.line(format!(
                "{};",
                self.continues.last().map_or("continue", String::as_str)
            )),
            Stmt::Return(values) => {
                let ret = self.ret.clone();
                match values.as_slice() {
                    [] => {}
                    [value] => {
                        let value = self.value_as(value, &ret);
                        if ret == "void" {
                            self.line(format!("(void)({value});"));
                        } else {
                            self.line(format!("mg_result = {value};"));
                        }
                    }
                    _ => {
                        if let Some(parts) = tuple(&ret) {
                            for (i, (value, part)) in values.iter().zip(parts).enumerate() {
                                let value = self.value_as(value, part);
                                self.line(format!("mg_result.v{i} = {value};"));
                            }
                        }
                    }
                }
                if self.return_label {
                    self.line("goto mg_return;");
                }
            }
        }
    }

    fn loop_block(&mut self, body: impl FnOnce(&mut Self)) {
        self.breaks.push("break".into());
        self.continues.push("continue".into());
        self.block(body);
        self.continues.pop();
        self.breaks.pop();
        self.line("}");
    }

    fn for_loop(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        step: Option<&Stmt>,
        body: &[Stmt],
    ) {
        self.line("{");
        self.block(|f| {
            if let Some(init) = init {
                f.stmt(init);
            }
            f.line("for (;;) {");
            f.loop_block(|f| {
                if let Some(cond) = cond {
                    let (ty, value) = f.capture(cond, None);
                    f.line(format!("if (!({})) break;", f.truth(&ty, &value)));
                }
                let step_label = step.map(|_| f.temp());
                if let Some(label) = &step_label {
                    f.continues.push(format!("goto {label}"));
                }
                f.line("{");
                f.block(|f| f.statements(body));
                f.line("}");
                if let Some((label, step)) = step_label.zip(step) {
                    f.continues.pop();
                    f.line(format!("{label}: ;"));
                    f.stmt(step);
                }
            });
        });
        self.line("}");
    }
}

fn receiver_type(project: &GrimoireProject, file: &ClassFile) -> String {
    let name = &file.class_name;
    if root(project, name).is_some() {
        name.clone()
    } else {
        format!("{name}*")
    }
}

fn method_signature(project: &GrimoireProject, file: &ClassFile, method: &MethodDef) -> String {
    let recv = (!method.is_static).then(|| format!("{} self", receiver_type(project, file)));
    format!(
        "static {} {}({})",
        c_type(&return_type(method)),
        implementation(&file.class_name, &method.name),
        signature(recv.into_iter().chain(params(&method.params)))
    )
}

fn ctor_signature(file: &ClassFile) -> String {
    let name = &file.class_name;
    let args = file
        .constructor
        .iter()
        .flat_map(|ctor| params(&ctor.params));
    format!("static {name} {name}_new({})", signature(args))
}

fn emit_method(f: &mut Function<'_, '_>, file: &ClassFile, method: &MethodDef) {
    f.ret = return_type(method);
    f.types.register(&f.ret);
    f.return_label = true;
    let ret = f.ret.clone();
    let name = &file.class_name;
    let qualified = format!("{name}.{}", method.name);
    let bench = annotated(method, "bench");
    let trace = annotated(method, "trace");
    let cache = cacheable(f.project(), method);
    for p in &method.params {
        f.scope.locals.insert(p.name.clone(), ty(&p.ty));
    }
    if ret != "void" {
        f.line(format!("{} mg_result = {{0}};", c_type(&ret)));
    }
    if bench {
        f.line("static unsigned mg_depth;");
        f.line("clock_t mg_start = mg_depth++ == 0 ? clock() : 0;");
    }
    if trace {
        let mut fmt = format!("[trace] -> {qualified}(");
        let mut args = Vec::new();
        for (i, p) in method.params.iter().enumerate() {
            if i > 0 {
                fmt.push_str(", ");
            }
            f.format_value(&ty(&p.ty), &variable(&p.name), &mut fmt, &mut args);
        }
        fmt.push_str(")\n");
        f.line(format!("{};", Function::format_call("printf", &fmt, args)));
    }
    if cache {
        f.line("struct mg_cache_entry {");
        f.indent += 1;
        f.line("struct mg_cache_entry* next;");
        if ret != "void" {
            f.line(format!("{} result;", c_type(&ret)));
        }
        for p in &method.params {
            f.line(format!("{} {};", c_type(&ty(&p.ty)), field(&p.name)));
        }
        f.indent -= 1;
        f.line("};");
        f.line("static struct mg_cache_entry* mg_cache;");
        f.line("struct mg_cache_entry mg_key = {0};");
        f.line("int mg_hit = 0;");
        for p in &method.params {
            f.line(format!(
                "mg_key.{} = {};",
                field(&p.name),
                variable(&p.name)
            ));
        }
        f.line("for (const struct mg_cache_entry* entry = mg_cache; entry; entry = entry->next) {");
        f.block(|f| {
            let conditions = method
                .params
                .iter()
                .map(|p| {
                    let t = ty(&p.ty);
                    equal(
                        f.project(),
                        &t,
                        &format!("entry->{}", field(&p.name)),
                        &t,
                        &variable(&p.name),
                    )
                })
                .collect::<Vec<_>>();
            let condition = if conditions.is_empty() {
                "1".into()
            } else {
                conditions.join(" && ")
            };
            let load = if ret == "void" {
                ""
            } else {
                "mg_result = entry->result; "
            };
            f.line(format!(
                "if ({condition}) {{ {load}mg_hit = 1; goto mg_return; }}"
            ));
        });
        f.line("}");
    }
    f.line("{");
    f.block(|f| f.parse(&method.body));
    f.line("}");
    f.line("mg_return: ;");
    if !method.is_static {
        let check = if let Some(base) = root(f.project(), name) {
            format!("(({base})self)->_vtbl->check(({base})self)")
        } else {
            format!("{name}__check(self)")
        };
        match error_slot(&ret) {
            Some(None) => f.line(format!("if (mg_result == NULL) {check};")),
            Some(Some(i)) => f.line(format!("if (mg_result.v{i} == NULL) {check};")),
            None => f.line(format!("{check};")),
        }
    }
    if cache {
        f.line("if (!mg_hit) {");
        f.block(|f| {
            f.line("struct mg_cache_entry* entry = magie_alloc(sizeof *entry);");
            f.line("*entry = mg_key;");
            if ret != "void" {
                f.line("entry->result = mg_result;");
            }
            f.line("entry->next = mg_cache;");
            f.line("mg_cache = entry;");
        });
        f.line("}");
    }
    if trace {
        let mut fmt = format!("[trace] <- {qualified}() = ");
        let mut args = Vec::new();
        f.format_value(&ret, "mg_result", &mut fmt, &mut args);
        fmt.push('\n');
        f.line(format!("{};", Function::format_call("printf", &fmt, args)));
    }
    if bench {
        f.line(format!("if (--mg_depth == 0) printf(\"[bench] {qualified}(): %.2f ms\\n\", 1000.0 * (double)(clock() - mg_start) / CLOCKS_PER_SEC);"));
    }
    if ret != "void" {
        f.line("return mg_result;");
    }
}

fn emit_class_bodies(
    out: &mut String,
    project: &GrimoireProject,
    file: &ClassFile,
    known: &[String],
    types: &mut Types,
) {
    let name = &file.class_name;
    let recv = receiver_type(project, file);
    let mut f = Function::new(project, file, true, None, known, types);
    if let Some(base) = file
        .extends
        .as_deref()
        .and_then(|name| class(project, name))
    {
        let base = &base.class_name;
        f.line(format!("{base}__check(({base})self);"));
    }
    for inv in &file.invariants {
        if let Ok(expr) = parse_expr_text(&inv.expr, known) {
            let (ty, test) = f.capture(&expr, None);
            let msg = string(&format!("Invariant failed: {}", inv.message));
            f.line(format!("assert(({}) && {msg});", f.truth(&ty, &test)));
        }
    }
    f.line("(void)self;");
    writeln!(
        out,
        "static void {name}__check({recv} self) {{\n{}}}\n",
        f.code
    )
    .unwrap();

    let mut f = Function::new(project, file, true, None, known, types);
    if let Some(base) = root(project, name) {
        f.line(format!("{name} self = magie_alloc(sizeof *self);"));
        f.line(format!("(({base})self)->_vtbl = &{name}_vtable;"));
    } else {
        f.line(format!("{name} mg_object = {{0}};"));
        f.line(format!("{name}* self = &mg_object;"));
    }
    for def in resolve_all_fields(project, name) {
        let def_ty = ty(&def.ty);
        let place = f.var(&def.name);
        if let Some(expr) = def
            .default_expr
            .as_ref()
            .and_then(|source| parse_expr_text(source, known).ok())
        {
            let value = f.value_as(&expr, &def_ty);
            f.line(format!("{place} = {value};"));
        } else {
            f.init_record(&def_ty, &place);
        }
    }
    if let Some(ctor) = &file.constructor {
        for p in &ctor.params {
            f.scope.locals.insert(p.name.clone(), ty(&p.ty));
        }
        f.parse(&ctor.body);
    }
    f.line(format!("{name}__check(self);"));
    if root(project, name).is_some() {
        f.line("return self;");
    } else {
        f.line("return *self;");
    }
    writeln!(out, "{} {{\n{}}}\n", ctor_signature(file), f.code).unwrap();

    for method in &file.methods {
        let mut f = Function::new(
            project,
            file,
            !method.is_static,
            method.receiver_name.as_deref(),
            known,
            types,
        );
        emit_method(&mut f, file, method);
        writeln!(
            out,
            "{} {{\n{}}}\n",
            method_signature(project, file, method),
            f.code
        )
        .unwrap();
    }
}

fn emit_record(
    out: &mut String,
    project: &GrimoireProject,
    name: &str,
    done: &mut HashSet<String>,
    order: &mut Vec<String>,
) {
    if !done.insert(name.into()) {
        return;
    }
    let class_file = class(project, name);
    let record = project
        .files
        .iter()
        .flat_map(|file| &file.structs)
        .find(|record| record.name == name);
    let fields = if let Some(file) = class_file {
        file.fields
            .iter()
            .map(|f| (&f.name, ty(&f.ty)))
            .collect::<Vec<_>>()
    } else if let Some(record) = record {
        record
            .members
            .iter()
            .map(|f| (&f.name, ty(&f.ty)))
            .collect()
    } else {
        return;
    };
    let parent = class_file
        .and_then(|f| f.extends.as_deref())
        .and_then(|name| class(project, name));
    if let Some(parent) = parent {
        emit_record(out, project, &parent.class_name, done, order);
    }
    for (_, field_ty) in &fields {
        if is_record(project, field_ty) {
            emit_record(out, project, field_ty, done, order);
        }
    }
    let base = root(project, name);
    let tag = if base.is_some() {
        format!("{name}_Obj")
    } else {
        name.into()
    };
    writeln!(out, "struct {tag} {{").unwrap();
    // The initial parent subobject gives an upcast a real C object of the target type.
    if let Some(parent) = parent {
        writeln!(out, "    {}_Obj _base;", parent.class_name).unwrap();
    } else if let Some(base) = base {
        writeln!(out, "    const {base}_VTable* _vtbl;").unwrap();
    } else if fields.is_empty() {
        out.push_str("    int _placeholder;\n");
    }
    for (name, field_ty) in fields {
        writeln!(out, "    {} {};", c_type(&field_ty), field(name)).unwrap();
    }
    out.push_str("};\n");
    if base.is_none() {
        order.push(name.into());
    }
}

fn emit_record_equality(out: &mut String, project: &GrimoireProject, records: &[String]) {
    for name in records {
        let members = if let Some(file) = class(project, name) {
            file.fields
                .iter()
                .map(|f| (&f.name, ty(&f.ty)))
                .collect::<Vec<_>>()
        } else {
            project
                .files
                .iter()
                .flat_map(|file| &file.structs)
                .find(|s| &s.name == name)
                .unwrap()
                .members
                .iter()
                .map(|f| (&f.name, ty(&f.ty)))
                .collect()
        };
        let tests = members
            .iter()
            .map(|(name, ty)| {
                let field = field(name);
                equal(
                    project,
                    ty,
                    &format!("a.{field}"),
                    ty,
                    &format!("b.{field}"),
                )
            })
            .collect::<Vec<_>>();
        let check = if tests.is_empty() {
            "((void)a, (void)b, 1)".into()
        } else {
            tests.join(" && ")
        };
        writeln!(
            out,
            "static int {name}__equal({name} a, {name} b) {{ return {check}; }}"
        )
        .unwrap();
    }
}

fn emit_collection(out: &mut String, project: &GrimoireProject, name: &str) {
    let (kind, elem) = collection(name).unwrap();
    let element = c_type(elem);
    let c = c_type(name);
    let ret = c_type(&format!("({elem},err)"));
    let eq = equal(
        project,
        elem,
        "self->items[(self->head + i) % self->cap]",
        elem,
        "value",
    );
    writeln!(
        out,
        r#"
struct {c}_Obj {{ size_t len, cap, head; {element}* items; }};
static {c} {c}_new(void) {{ return magie_alloc(sizeof(struct {c}_Obj)); }}
static int {c}_len({c} self) {{ return (int)self->len; }}
static int {c}_isEmpty({c} self) {{ return self->len == 0; }}
static void {c}_append({c} self, {element} value) {{
    if (self->len == self->cap) {{
        size_t cap = self->cap ? self->cap * 2 : 8;
        {element}* items = magie_alloc(cap * sizeof *items);
        for (size_t i = 0; i < self->len; ++i)
            items[i] = self->items[(self->head + i) % self->cap];
        free(self->items);
        self->items = items;
        self->head = 0;
        self->cap = cap;
    }}
    self->items[(self->head + self->len++) % self->cap] = value;
}}"#
    )
    .unwrap();
    let add = if kind == "List" { "add" } else { "push" };
    writeln!(
        out,
        "static void {c}_{add}({c} self, {element} value) {{ {c}_append(self, value); }}"
    )
    .unwrap();
    let offset = if kind == "Queue" {
        "self->head"
    } else {
        "(self->head + self->len - 1) % self->cap"
    };
    let after_pop = if kind == "Queue" {
        "self->head = (self->head + 1) % self->cap;"
    } else {
        ""
    };
    writeln!(
        out,
        r#"
static {ret} {c}_peek({c} self) {{
    {ret} result = {{0}};
    if (!self->len) result.v1 = "empty {kind}";
    else result.v0 = self->items[{offset}];
    return result;
}}
static {ret} {c}_pop({c} self) {{
    {ret} result = {c}_peek(self);
    if (!result.v1) {{ --self->len; {after_pop} }}
    return result;
}}"#
    )
    .unwrap();
    if kind == "List" {
        writeln!(
            out,
            r#"
static size_t {c}_index({c} self, long long i) {{
    if (i < 0) i += (long long)self->len;
    if (i < 0 || (size_t)i >= self->len) abort();
    return (size_t)i;
}}
static {element} {c}_get({c} self, int i) {{ return self->items[{c}_index(self, i)]; }}
static void {c}_set({c} self, int i, {element} value) {{ self->items[{c}_index(self, i)] = value; }}
static int {c}_contains({c} self, {element} value) {{
    for (size_t i = 0; i < self->len; ++i) if ({eq}) return 1;
    return 0;
}}
static void {c}_reverse({c} self) {{
    for (size_t i = 0; i < self->len / 2; ++i) {{
        size_t j = self->len - 1 - i;
        {element} tmp = self->items[i];
        self->items[i] = self->items[j];
        self->items[j] = tmp;
    }}
}}"#
        )
        .unwrap();
    }
}

fn emit_dispatch(
    out: &mut String,
    project: &GrimoireProject,
    classes: &[&ClassFile],
    interfaces: &[&ClassFile],
) {
    for iface in interfaces {
        let name = &iface.class_name;
        writeln!(out, "struct {name}_VTable {{").unwrap();
        if iface.methods.is_empty() {
            out.push_str("    int _placeholder;\n");
        }
        for m in &iface.methods {
            writeln!(
                out,
                "    {} (*{})({});",
                c_type(&return_type(m)),
                field(&m.name),
                list(std::iter::once("void* self".into()).chain(params(&m.params)))
            )
            .unwrap();
        }
        out.push_str("};\n");
    }
    for file in classes {
        let name = &file.class_name;
        if root(project, name) != Some(name) {
            continue;
        }
        writeln!(out, "struct {name}_VTable {{\n    void (*check)({name});").unwrap();
        for iface in interfaces {
            let iface = &iface.class_name;
            writeln!(out, "    const {iface}_VTable* as_{iface};").unwrap();
        }
        for (declaration, m) in vtable_slots(project, name) {
            let slot = select(project, &declaration.class_name, &m.name);
            writeln!(
                out,
                "    {} (*{slot})({});",
                c_type(&return_type(m)),
                list(std::iter::once(format!("{name} self")).chain(params(&m.params)))
            )
            .unwrap();
        }
        out.push_str("};\n");
    }

    for file in classes {
        let name = &file.class_name;
        let base = root(project, name);
        for iface in interfaces {
            let iface_name = &iface.class_name;
            if !implements(project, name, iface_name) {
                continue;
            }
            for m in &iface.methods {
                let Some((owner, target)) = method(project, name, &m.name) else {
                    continue;
                };
                let recv = receiver_type(project, owner);
                let thunk = format!("{name}__{iface_name}_{}", mangle(&m.name));
                let ret = return_type(m);
                let prefix = if ret == "void" { "" } else { "return " };
                let fun = implementation(&owner.class_name, &target.name);
                let args = call_args(&format!("({recv})self"), &m.params);
                writeln!(
                    out,
                    "static {} {thunk}({}) {{ {prefix}{fun}({args}); }}",
                    c_type(&ret),
                    list(std::iter::once("void* self".into()).chain(params(&m.params)))
                )
                .unwrap();
            }
            writeln!(
                out,
                "static const {iface_name}_VTable {name}_as_{iface_name}_vtbl = {{"
            )
            .unwrap();
            if iface.methods.is_empty() {
                out.push_str("    0,\n");
            }
            for m in &iface.methods {
                if method(project, name, &m.name).is_some() {
                    writeln!(
                        out,
                        "    .{} = {name}__{iface_name}_{},",
                        field(&m.name),
                        mangle(&m.name)
                    )
                    .unwrap();
                }
            }
            out.push_str("};\n");
        }

        if let Some(base) = base {
            writeln!(out, "static void {name}__dispatch_check({base} self) {{ {name}__check(({name})self); }}").unwrap();
            let slots = vtable_slots(project, base);
            let mut entries = Vec::new();
            for (declaration, m) in slots {
                if !lineage(project, name).contains(&declaration) {
                    continue;
                }
                let Some((owner, target)) = method(project, name, &m.name) else {
                    continue;
                };
                if target.is_static {
                    continue;
                }
                let slot = select(project, &declaration.class_name, &m.name);
                let thunk = format!("{name}__{slot}");
                let ret = return_type(m);
                let prefix = if ret == "void" { "" } else { "return " };
                let args = call_args(&format!("({})self", owner.class_name), &m.params);
                let fun = implementation(&owner.class_name, &target.name);
                writeln!(
                    out,
                    "static {} {thunk}({}) {{ {prefix}{fun}({args}); }}",
                    c_type(&ret),
                    list(std::iter::once(format!("{base} self")).chain(params(&m.params)))
                )
                .unwrap();
                entries.push(format!("    .{slot} = {thunk},"));
            }
            writeln!(out, "static const {base}_VTable {name}_vtable = {{\n    .check = {name}__dispatch_check,").unwrap();
            for iface in interfaces {
                let iface = &iface.class_name;
                if implements(project, name, iface) {
                    writeln!(out, "    .as_{iface} = &{name}_as_{iface}_vtbl,").unwrap();
                }
            }
            for entry in entries {
                writeln!(out, "{entry}").unwrap();
            }
            out.push_str("};\n");
        }

        for iface in interfaces {
            let iface = &iface.class_name;
            if let Some(base) = base {
                writeln!(
                    out,
                    r#"static {iface} {name}__as_{iface}({name} self) {{
    if (!self) return ({iface}){{0}};
    const {iface}_VTable* table = (({base})self)->_vtbl->as_{iface};
    if (!table) abort();
    return ({iface}){{ self, table }};
}}"#
                )
                .unwrap();
            } else if implements(project, name, iface) {
                writeln!(
                    out,
                    r#"static {iface} {name}__as_{iface}({name} self) {{
    {name}* boxed = magie_alloc(sizeof *boxed);
    *boxed = self;
    return ({iface}){{ boxed, &{name}_as_{iface}_vtbl }};
}}"#
                )
                .unwrap();
            }
        }
    }
}

/// Generates one self-contained C99 translation unit.
pub fn generate_project_c(project: &GrimoireProject) -> String {
    let known = collect_all_types(project);
    let classes = project
        .files
        .iter()
        .filter(|file| file.kind == PlaneKind::Class)
        .collect::<Vec<_>>();
    let interfaces = project
        .files
        .iter()
        .filter(|file| file.kind == PlaneKind::Interface)
        .collect::<Vec<_>>();
    let mut includes: BTreeSet<&str> = [
        "<assert.h>",
        "<math.h>",
        "<stdarg.h>",
        "<stdio.h>",
        "<stdlib.h>",
        "<string.h>",
        "<time.h>",
    ]
    .into();
    includes.extend(
        project
            .files
            .iter()
            .flat_map(|file| &file.imports)
            .filter(|import| import.is_stdlib)
            .map(|import| import.target.as_str()),
    );
    let mut out = String::new();
    for include in includes {
        writeln!(out, "#include {include}").unwrap();
    }
    out.push_str(PRELUDE);

    let mut types = Types::default();
    for file in &project.files {
        for name in file
            .fields
            .iter()
            .map(|f| &f.ty)
            .chain(
                file.structs
                    .iter()
                    .flat_map(|s| s.members.iter().map(|m| &m.ty)),
            )
            .chain(
                file.methods
                    .iter()
                    .flat_map(|m| m.params.iter().map(|p| &p.ty)),
            )
            .chain(
                file.constructor
                    .iter()
                    .flat_map(|c| c.params.iter().map(|p| &p.ty)),
            )
        {
            types.register(&ty(name));
        }
        for method in &file.methods {
            types.register(&return_type(method));
        }
    }
    // Inferred collection and tuple types are discovered while lowering method bodies.
    let mut bodies = String::new();
    for file in &classes {
        emit_class_bodies(&mut bodies, project, file, &known, &mut types);
    }

    for file in &project.files {
        let name = &file.class_name;
        match file.kind {
            PlaneKind::Class => {
                if let Some(base) = root(project, name) {
                    if base == name {
                        writeln!(out, "typedef struct {base}_VTable {base}_VTable;").unwrap();
                    }
                    writeln!(
                        out,
                        "typedef struct {name}_Obj {name}_Obj;\ntypedef {name}_Obj* {name};"
                    )
                    .unwrap();
                } else {
                    writeln!(out, "typedef struct {name} {name};").unwrap();
                }
            }
            PlaneKind::Interface => {
                writeln!(out, "typedef struct {name}_VTable {name}_VTable;\ntypedef struct {{ void* data; const {name}_VTable* vtbl; }} {name};").unwrap();
            }
            PlaneKind::Enum => {
                let mut variants = file
                    .enum_variants
                    .iter()
                    .enumerate()
                    .map(|(i, variant)| format!("{name}_{} = {i}", mangle(variant)))
                    .collect::<Vec<_>>();
                if variants.is_empty() {
                    variants.push(format!("{name}__empty = 0"));
                }
                writeln!(out, "typedef enum {{ {} }} {name};", variants.join(", ")).unwrap();
                writeln!(
                    out,
                    "static const char* {name}_to_string({name} value) {{\n    switch (value) {{"
                )
                .unwrap();
                for variant in &file.enum_variants {
                    writeln!(
                        out,
                        "    case {name}_{}: return {};",
                        mangle(variant),
                        string(variant)
                    )
                    .unwrap();
                }
                out.push_str("    default: return \"?\";\n    }\n}\n");
            }
        }
        for record in &file.structs {
            let name = &record.name;
            writeln!(out, "typedef struct {name} {name};").unwrap();
        }
    }
    for name in &types.collections {
        let name = c_type(name);
        writeln!(out, "typedef struct {name}_Obj* {name};").unwrap();
    }
    let mut done = HashSet::new();
    let mut records = Vec::new();
    for name in project
        .files
        .iter()
        .flat_map(|file| file.structs.iter().map(|s| &s.name))
        .chain(classes.iter().map(|file| &file.class_name))
    {
        emit_record(&mut out, project, name, &mut done, &mut records);
    }
    emit_record_equality(&mut out, project, &records);
    for name in &types.tuples {
        let fields = tuple(name)
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, part)| format!("{} v{i};", c_type(part)))
            .collect::<Vec<_>>();
        writeln!(
            out,
            "typedef struct {{ {} }} {};",
            fields.join(" "),
            c_type(name)
        )
        .unwrap();
    }
    for name in &types.collections {
        emit_collection(&mut out, project, name);
    }
    for file in &classes {
        let name = &file.class_name;
        writeln!(
            out,
            "static void {name}__check({});",
            receiver_type(project, file)
        )
        .unwrap();
        writeln!(out, "{};", ctor_signature(file)).unwrap();
        for method in &file.methods {
            writeln!(out, "{};", method_signature(project, file, method)).unwrap();
        }
    }
    emit_dispatch(&mut out, project, &classes, &interfaces);
    out.push_str(&bodies);
    if let Some(file) = classes
        .iter()
        .find(|file| file.class_name == project.entry_class && file.is_entry)
        .or_else(|| {
            classes
                .iter()
                .find(|file| file.class_name == project.entry_class || file.is_entry)
        })
    {
        if let Some(main) = file.methods.iter().find(|m| m.name == "main") {
            let name = &file.class_name;
            let call = if main.is_static {
                format!("{name}_main()")
            } else if root(project, name).is_some() {
                format!("{name}_main(({name}_new()))")
            } else {
                format!("{name} mg_entry = {name}_new(); return {name}_main(&mg_entry)")
            };
            if !main.is_static && root(project, name).is_none() {
                writeln!(out, "int main(void) {{ {call}; }}").unwrap();
            } else if return_type(main) == "void" {
                writeln!(out, "int main(void) {{ {call}; return 0; }}").unwrap();
            } else {
                writeln!(out, "int main(void) {{ return {call}; }}").unwrap();
            }
        }
    }
    out
}
