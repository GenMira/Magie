use crate::backend::{ancestors, collection, find_type, tuple, Scope};
use crate::c_gen::collect_all_types;
use crate::ir::{
    ClassFile, Expr, GrimoireProject, InterpPart, LValue, MethodDef, MethodLineError, ParamDef,
    PlaneKind, Stmt, Visibility,
};
use crate::parser::{
    analyze_body, analyze_method_body, parse_expr_text, parse_methods_buffer, BodyAnalysis,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub file_id: String,
    pub zone_id: String,
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub line: Option<usize>,
}

fn diagnostic(
    cf: &ClassFile,
    zone_id: impl Into<String>,
    severity: &str,
    message: String,
    line: Option<usize>,
) -> Diagnostic {
    Diagnostic {
        file_id: cf.id.clone(),
        zone_id: zone_id.into(),
        severity: severity.into(),
        message,
        line,
    }
}

fn compatible(a: &MethodDef, b: &MethodDef) -> bool {
    a.name == b.name
        && a.is_static == b.is_static
        && a.return_type.split_whitespace().collect::<String>()
            == b.return_type.split_whitespace().collect::<String>()
        && a.params
            .iter()
            .map(|p| p.ty.as_str())
            .eq(b.params.iter().map(|p| p.ty.as_str()))
}

fn can_propagate(method: &MethodDef) -> bool {
    if let Some(ty) = method.return_types.last() {
        return ty.trim() == "err";
    }
    let ty = method.return_type.trim();
    ty == "err"
        || ty
            .strip_prefix('(')
            .and_then(|ty| ty.strip_suffix(')'))
            .and_then(|ty| ty.rsplit_once(','))
            .is_some_and(|(_, last)| last.trim() == "err")
}

fn syntax_diagnostic(cf: &ClassFile, error: &MethodLineError, line: Option<usize>) -> Diagnostic {
    diagnostic(cf, &error.zone_id, "error", error.message.clone(), line)
}

struct VisibilityCheck<'a> {
    file_id: &'a str,
    zone: &'a str,
    body: &'a BodyAnalysis,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl VisibilityCheck<'_> {
    fn run(&mut self, mut scope: Scope<'_>, params: &[ParamDef]) {
        for param in params {
            scope
                .locals
                .insert(param.name.clone(), scope.type_name(&param.ty));
        }
        self.statements(&mut scope, &self.body.statements);
    }

    fn report(&mut self, name: &str, message: String) {
        // Compound assignments visit the original left expression as part of the
        // right-hand side. Its cloned assignment target has no source location.
        if let Some((index, line)) = self.body.access_location(name) {
            self.diagnostics.push(Diagnostic {
                file_id: self.file_id.into(),
                zone_id: format!("{}:L{}", self.zone, index + 1),
                severity: "error".into(),
                message,
                line: line.or(Some(index + 1)),
            });
        }
    }

    fn field(&mut self, scope: &Scope<'_>, target: &str, name: &str) {
        if let Some((owner, field)) = scope.field_owner(target, name) {
            if field.visibility == Visibility::Private && !std::ptr::eq(owner, scope.file) {
                self.report(
                    name,
                    format!(
                        "private フィールド `{}.{name}` には `{}` からアクセスできません",
                        owner.class_name, scope.file.class_name,
                    ),
                );
            }
        }
    }

    fn method(&mut self, scope: &Scope<'_>, target: &str, name: &str) {
        if let Some((owner, method)) = scope.method_owner(target, name) {
            if method.visibility == Visibility::Private && !std::ptr::eq(owner, scope.file) {
                self.report(
                    name,
                    format!(
                        "private メソッド `{}.{name}()` は `{}` から呼び出せません",
                        owner.class_name, scope.file.class_name,
                    ),
                );
            }
        }
    }

    fn bare_field(&mut self, scope: &Scope<'_>, name: &str) {
        if scope.has_self && !scope.is_self(name) && !scope.locals.contains_key(name) {
            self.field(scope, &scope.type_name(&scope.file.class_name), name);
        }
    }

    fn expressions(&mut self, scope: &Scope<'_>, expressions: &[Expr]) {
        for expr in expressions {
            self.expression(scope, expr);
        }
    }

    fn expression(&mut self, scope: &Scope<'_>, expr: &Expr) {
        match expr {
            Expr::Var(name) => self.bare_field(scope, name),
            Expr::FieldAccess { object, field } => {
                self.expression(scope, object);
                self.field(scope, &scope.expr_type(object, None), field);
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                self.expression(scope, receiver);
                self.method(scope, &scope.expr_type(receiver, None), method);
                self.expressions(scope, args);
            }
            Expr::Call { name, args } => {
                if !matches!(name.as_str(), "err" | "println" | "printf") {
                    self.method(scope, &scope.type_name(&scope.file.class_name), name);
                }
                self.expressions(scope, args);
            }
            Expr::New { args, .. } | Expr::ListLit { items: args, .. } => {
                self.expressions(scope, args)
            }
            Expr::Index { object, index }
            | Expr::Binary {
                left: object,
                right: index,
                ..
            } => {
                self.expression(scope, object);
                self.expression(scope, index);
            }
            Expr::Unary { expr, .. } | Expr::TryPropagate(expr) => self.expression(scope, expr),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.expression(scope, cond);
                self.expression(scope, then_expr);
                self.expression(scope, else_expr);
            }
            Expr::InterpStr(parts) => {
                for part in parts {
                    if let InterpPart::Expr(expr) = part {
                        self.expression(scope, expr);
                    }
                }
            }
            Expr::IntLit(_)
            | Expr::DoubleLit(_)
            | Expr::StrLit(_)
            | Expr::BoolLit(_)
            | Expr::Nil => {}
        }
    }

    fn statements(&mut self, scope: &mut Scope<'_>, statements: &[Stmt]) {
        for stmt in statements {
            self.statement(scope, stmt);
        }
    }

    fn statement(&mut self, scope: &mut Scope<'_>, stmt: &Stmt) {
        match stmt {
            Stmt::VarDecl { ty, vars } => {
                for (name, init) in vars {
                    if let Some(init) = init {
                        self.expression(scope, init);
                    }
                    let ty = if ty == "var" {
                        init.as_ref()
                            .map_or_else(|| "int".into(), |expr| scope.expr_type(expr, None))
                    } else {
                        scope.type_name(ty)
                    };
                    scope.locals.insert(name.clone(), ty);
                }
            }
            Stmt::MultiVarDecl { ty, names, values } => {
                self.expressions(scope, values);
                let inferred: Vec<_> = values
                    .iter()
                    .map(|value| scope.expr_type(value, None))
                    .collect();
                if let [first] = inferred.as_slice() {
                    if let Some(parts) = tuple(first) {
                        scope.locals.extend(
                            names
                                .iter()
                                .cloned()
                                .zip(parts.into_iter().map(str::to_owned)),
                        );
                        return;
                    }
                }
                for (name, inferred) in names.iter().zip(inferred) {
                    let ty = if ty == "var" {
                        inferred
                    } else {
                        scope.type_name(ty)
                    };
                    scope.locals.insert(name.clone(), ty);
                }
            }
            Stmt::Assign { target, expr } => {
                match target {
                    LValue::Var(name) => self.bare_field(scope, name),
                    LValue::Field(object, field) => {
                        self.expression(scope, object);
                        self.field(scope, &scope.expr_type(object, None), field);
                    }
                    LValue::Index(object, index) => {
                        self.expression(scope, object);
                        self.expression(scope, index);
                    }
                }
                self.expression(scope, expr);
            }
            Stmt::ExprStmt(expr) => self.expression(scope, expr),
            Stmt::Return(values) => self.expressions(scope, values),
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                self.expression(scope, cond);
                self.statements(&mut scope.clone(), then_body);
                self.statements(&mut scope.clone(), else_body);
            }
            Stmt::While { cond, body } => {
                self.expression(scope, cond);
                self.statements(&mut scope.clone(), body);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                let mut inner = scope.clone();
                if let Some(init) = init {
                    self.statement(&mut inner, init);
                }
                if let Some(cond) = cond {
                    self.expression(&inner, cond);
                }
                self.statements(&mut inner.clone(), body);
                if let Some(step) = step {
                    self.statement(&mut inner, step);
                }
            }
            Stmt::ForRange {
                var,
                start,
                end,
                body,
                ..
            } => {
                self.expression(scope, start);
                self.expression(scope, end);
                let mut inner = scope.clone();
                inner.locals.insert(var.clone(), "int".into());
                self.statements(&mut inner, body);
            }
            Stmt::ForEach {
                index_var,
                item_var,
                iter,
                body,
            } => {
                self.expression(scope, iter);
                let mut inner = scope.clone();
                if let Some(index) = index_var {
                    inner.locals.insert(index.clone(), "int".into());
                }
                let iter_ty = scope.expr_type(iter, None);
                if let Some((_, element)) = collection(&iter_ty) {
                    inner.locals.insert(item_var.clone(), element.into());
                }
                self.statements(&mut inner, body);
            }
            Stmt::Switch {
                expr,
                cases,
                default_body,
            } => {
                self.expression(scope, expr);
                for (values, body) in cases {
                    self.expressions(scope, values);
                    self.statements(&mut scope.clone(), body);
                }
                self.statements(&mut scope.clone(), default_body);
            }
            Stmt::Empty | Stmt::Break | Stmt::Continue => {}
        }
    }
}

/// Validates type relationships, annotations, contracts, and method bodies.
pub fn check_project(project: &GrimoireProject) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let known_types = collect_all_types(project);

    for cf in &project.files {
        for imp in &cf.imports {
            if !imp.is_stdlib
                && !imp.target.trim().is_empty()
                && find_type(project, cf, &imp.target).is_none()
            {
                diags.push(diagnostic(
                    cf,
                    &imp.id,
                    "error",
                    format!(
                        "未解決の import `{}`（対象型平面が存在しません）",
                        imp.target
                    ),
                    None,
                ));
            }
        }
        if let Some(parent) = &cf.extends {
            if !find_type(project, cf, parent).is_some_and(|f| f.kind == PlaneKind::Class) {
                diags.push(diagnostic(
                    cf,
                    format!("{}:extends", cf.id),
                    "error",
                    format!("継承元クラス `{parent}` が見つかりません"),
                    None,
                ));
            }
        }
        let parents = ancestors(project, cf);
        for name in &cf.implements {
            let zone = format!("{}:implements", cf.id);
            let Some(interface) = find_type(project, cf, name) else {
                diags.push(diagnostic(
                    cf,
                    zone,
                    "error",
                    format!("Interface `{name}` was not found"),
                    None,
                ));
                continue;
            };
            if interface.kind != PlaneKind::Interface {
                diags.push(diagnostic(
                    cf,
                    zone,
                    "error",
                    format!("`{name}` is not an interface"),
                    None,
                ));
                continue;
            }
            for required in &interface.methods {
                let implemented = std::iter::once(cf)
                    .chain(parents.iter().copied())
                    .flat_map(|f| &f.methods)
                    .find(|method| method.name == required.name);
                if !implemented.is_some_and(|method| compatible(method, required)) {
                    diags.push(diagnostic(
                        cf,
                        &zone,
                        "error",
                        format!(
                            "Interface `{name}` requires a compatible method `{}`",
                            required.name
                        ),
                        None,
                    ));
                }
            }
        }
        for inv in &cf.invariants {
            if !inv.expr.trim().is_empty() {
                if let Err(e) = parse_expr_text(&inv.expr, &known_types) {
                    diags.push(diagnostic(
                        cf,
                        &inv.id,
                        "error",
                        format!("不変条件の構文エラー: {e}"),
                        None,
                    ));
                }
            }
        }
        if let Some(ctor) = &cf.constructor {
            let body = analyze_body(&ctor.id, &ctor.body, &ctor.line_map, &known_types);
            let file_id = ctor.origin_file.as_deref().unwrap_or(&cf.id);
            for e in &body.errors {
                let mut diagnostic = syntax_diagnostic(cf, e, Some(e.line));
                diagnostic.file_id = file_id.into();
                diags.push(diagnostic);
            }
            VisibilityCheck {
                file_id,
                zone: &ctor.id,
                body: &body,
                diagnostics: &mut diags,
            }
            .run(Scope::for_visibility(project, cf, true, None), &ctor.params);
        }

        let interfaces: Vec<_> = std::iter::once(cf)
            .chain(parents.iter().copied())
            .flat_map(|file| {
                file.implements
                    .iter()
                    .filter_map(|name| find_type(project, file, name))
            })
            .filter(|file| file.kind == PlaneKind::Interface)
            .collect();
        if let Some(source) = &cf.methods_source {
            // Errors outside a parsed method have no MethodDef on which to store them.
            let parsed = parse_methods_buffer(source, &cf.class_name, cf.kind, &known_types);
            diags.extend(
                parsed
                    .errors
                    .iter()
                    .filter(|e| e.zone_id.starts_with("buffer:"))
                    .map(|e| syntax_diagnostic(cf, e, Some(e.line))),
            );
        }
        for method in &cf.methods {
            let first_diagnostic = diags.len();
            let file_id = method.origin_file.as_deref().unwrap_or(&cf.id);
            let signature_line =
                (method.source_start_line != 0).then_some(method.source_start_line);
            if cf.kind == PlaneKind::Interface
                && (!method.body.is_empty() || method.is_expr_body)
                && !method
                    .parse_errors
                    .iter()
                    .any(|e| e.body_index == usize::MAX)
            {
                diags.push(diagnostic(
                    cf,
                    &method.id,
                    "error",
                    "Interface methods must be signatures".into(),
                    signature_line,
                ));
            }
            for annotation in &method.annotations {
                if !matches!(
                    annotation.as_str(),
                    "cache" | "override" | "bench" | "trace"
                ) {
                    diags.push(diagnostic(
                        cf,
                        &method.id,
                        "warning",
                        format!("Unknown annotation `@{annotation}`"),
                        signature_line,
                    ));
                } else if annotation == "override" {
                    let inherited = parents
                        .iter()
                        .chain(&interfaces)
                        .flat_map(|f| &f.methods)
                        .any(|inherited| compatible(method, inherited));
                    if !inherited {
                        diags.push(diagnostic(cf, &method.id, "error", format!(
                            "`@override` requires a compatible parent or interface method named `{}`", method.name),
                            signature_line));
                    }
                }
            }

            let analysis = analyze_method_body(method, &known_types);
            let mut seen = HashSet::new();
            let mut invalid = HashSet::new();
            for error in method.parse_errors.iter().chain(&analysis.errors) {
                if seen.insert((error.body_index, error.line)) {
                    invalid.insert(error.body_index);
                    let line = (error.line != 0
                        && (error.body_index == usize::MAX
                            || method.line_map.get(error.body_index).is_some()
                            || method.parse_errors.iter().any(|e| e == error)))
                    .then_some(error.line);
                    diags.push(syntax_diagnostic(cf, error, line));
                }
            }
            VisibilityCheck {
                file_id,
                zone: &method.id,
                body: &analysis,
                diagnostics: &mut diags,
            }
            .run(
                Scope::for_visibility(
                    project,
                    cf,
                    !method.is_static,
                    method.receiver_name.as_deref(),
                ),
                &method.params,
            );
            if !can_propagate(method) {
                let mut seen = HashSet::new();
                for (idx, line) in analysis.tries {
                    if !invalid.contains(&idx) && seen.insert((idx, line)) {
                        diags.push(diagnostic(
                            cf,
                            format!("{}:L{}", method.id, idx + 1),
                            "error",
                            "`?` requires the method's last return type to be `err`".into(),
                            line,
                        ));
                    }
                }
            }
            if method.origin_file.is_some() {
                for diag in &mut diags[first_diagnostic..] {
                    diag.file_id = file_id.into();
                }
            }
        }
    }
    diags
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, kind: PlaneKind, source: &str) -> ClassFile {
        let parsed = parse_methods_buffer(source, name, kind, &[]);
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        ClassFile {
            id: name.into(),
            class_name: name.into(),
            package: "test".into(),
            kind,
            methods: parsed.methods,
            enum_variants: Vec::new(),
            methods_source: None,
            is_entry: false,
            summary: String::new(),
            imports: Vec::new(),
            extends: None,
            implements: Vec::new(),
            invariants: Vec::new(),
            fields: Vec::new(),
            structs: Vec::new(),
            constructor: None,
        }
    }

    #[test]
    fn checks_interfaces_inheritance_annotations_and_propagation() {
        let iface = file(
            "Solver",
            PlaneKind::Interface,
            "func solve(int a) (int, err)",
        );
        let mut parent = file(
            "Base",
            PlaneKind::Class,
            r#"@override
func (Base b) solve(int input) (int, err) {
    if ready {
        return b.compute()?, nil
    } else {
        return 0, nil
    }
}
"#,
        );
        parent.implements = vec!["Solver".into()];
        let mut child = file(
            "Child",
            PlaneKind::Class,
            r#"@override
@other
func (Child c) missing() int {
    if ready {
        return $"error={c.compute()?}"
    }
    return flag ? 1 : 2
}
"#,
        );
        child.extends = Some("Base".into());
        child.implements = vec!["test.Solver".into(), "Base".into(), "Unknown".into()];
        let project = GrimoireProject {
            name: "test".into(),
            entry_class: String::new(),
            files: vec![iface, parent, child],
        };
        let diags = check_project(&project);
        assert_eq!(diags.len(), 5, "{diags:?}");
        assert!(diags.iter().all(|d| d.file_id == "Child"));
        assert!(diags
            .iter()
            .any(|d| d.message.contains("@override") && d.line == Some(3)));
        assert!(diags
            .iter()
            .any(|d| d.message.contains("@other") && d.severity == "warning"));
        assert!(diags
            .iter()
            .any(|d| d.message.contains("last return type") && d.line == Some(5)));

        let mut project = project;
        project.files[1].methods.clear();
        assert!(check_project(&project)
            .iter()
            .any(|d| d.file_id == "Base" && d.message.contains("compatible method `solve`")));
    }

    #[test]
    fn enforces_private_members_in_constructors_and_methods() {
        let sources = [
            (
                "Student.magie",
                r#"package school
class Student {
    int grade
    struct Profile { int level }
    public Profile profile
    private func (Student s) secret() int => s.grade
    private static func hidden() int => 1
}
class Teacher extends Student {
    new Teacher(Student s) {
        if true { s.grade = 2 }
    }
    public func (Teacher t) inspect(Student s) {
        var other = s
        println(
            other.grade
        )
        println($"value {s.secret()}")
        println(s.profile.level)
        t.grade += 1
        Student.hidden()
    }
}
"#,
            ),
            (
                "Actions.magie",
                r#"package school
public func (Student s) own() int => s.grade + s.secret() + Student.hidden()
public func (Teacher t) foreign() int => t.secret()
"#,
            ),
        ]
        .map(|(id, text)| (id.into(), text.into()));
        let loaded = crate::source::load_project_from_sources("school", &sources);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let errors = check_project(&loaded.project);
        assert_eq!(errors.len(), 6, "{errors:?}");
        assert!(errors.iter().all(|e| e.severity == "error"));
        let expected = [
            (
                "Student.magie",
                11,
                "ctor:Teacher:L1",
                "private フィールド `Student.grade` には `Teacher` からアクセスできません",
            ),
            (
                "Student.magie",
                16,
                "m:inspect:L3",
                "private フィールド `Student.grade` には `Teacher` からアクセスできません",
            ),
            (
                "Student.magie",
                18,
                "m:inspect:L5",
                "private メソッド `Student.secret()` は `Teacher` から呼び出せません",
            ),
            (
                "Student.magie",
                20,
                "m:inspect:L7",
                "private フィールド `Student.grade` には `Teacher` からアクセスできません",
            ),
            (
                "Student.magie",
                21,
                "m:inspect:L8",
                "private メソッド `Student.hidden()` は `Teacher` から呼び出せません",
            ),
            (
                "Actions.magie",
                3,
                "m:foreign:L1",
                "private メソッド `Student.secret()` は `Teacher` から呼び出せません",
            ),
        ];
        for (file, line, zone, message) in expected {
            assert!(
                errors.iter().any(|e| {
                    e.file_id == file
                        && e.line == Some(line)
                        && e.zone_id == zone
                        && e.message == message
                }),
                "missing {file}:{line} {zone}: {errors:?}"
            );
        }
    }

    #[test]
    fn visibility_uses_the_declaring_package_and_collection_element_type() {
        let sources = [
            ("Other.magie", "package other\nclass Student { int grade }"),
            (
                "Student.magie",
                r#"package school
class Student {
    private func (Student s) seek(List<other.Student> others) int {
        for other in others {
            return other.grade
        }
        return 0
    }
}
"#,
            ),
        ]
        .map(|(id, text)| (id.into(), text.into()));
        let loaded = crate::source::load_project_from_sources("school", &sources);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let errors = check_project(&loaded.project);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].file_id, "Student.magie");
        assert_eq!(errors[0].line, Some(5));
        assert!(errors[0].message.contains("`Student.grade`"));
    }

    #[test]
    fn checker_synchronizes_recovered_body_lines() {
        let source = "func a() int {\n  if ready {\n    var x =\n  } else {\n    return f()?\n  }\n  return 0\n}\nbroken\n";
        let parsed = parse_methods_buffer(source, "Example", PlaneKind::Class, &[]);
        let mut cf = file("Example", PlaneKind::Class, "");
        cf.methods = parsed.methods;
        cf.methods_source = Some(source.into());
        let project = GrimoireProject {
            name: "test".into(),
            entry_class: String::new(),
            files: vec![cf],
        };
        let mut lines: Vec<_> = check_project(&project)
            .into_iter()
            .map(|d| d.line.unwrap())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, [3, 5, 9]);
    }
}
