use crate::c_gen::collect_all_types;
use crate::ir::{ClassFile, GrimoireProject, MethodDef, MethodLineError, PlaneKind};
use crate::parser::{analyze_method_body, parse_expr_text, parse_methods_buffer, parse_stmt_line};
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

fn find_type<'a>(
    project: &'a GrimoireProject,
    cf: &ClassFile,
    name: &str,
) -> Option<&'a ClassFile> {
    let qualified = |target: &str| {
        let (package, name) = target.rsplit_once('.')?;
        project
            .files
            .iter()
            .find(|f| f.package == package && f.class_name == name)
    };
    if name.contains('.') {
        return qualified(name);
    }
    project
        .files
        .iter()
        .find(|f| f.package == cf.package && f.class_name == name)
        .or_else(|| {
            cf.imports
                .iter()
                .filter(|i| !i.is_stdlib)
                .filter(|i| i.target.rsplit('.').next() == Some(name))
                .find_map(|i| qualified(&i.target))
        })
        .or_else(|| project.files.iter().find(|f| f.class_name == name))
}

fn ancestors<'a>(project: &'a GrimoireProject, cf: &'a ClassFile) -> Vec<&'a ClassFile> {
    let mut ancestors = Vec::new();
    let mut seen = HashSet::from([cf.id.as_str()]);
    let mut current = cf;
    while let Some(parent) = current
        .extends
        .as_deref()
        .and_then(|name| find_type(project, current, name))
    {
        if parent.kind != PlaneKind::Class || !seen.insert(&parent.id) {
            break;
        }
        ancestors.push(parent);
        current = parent;
    }
    ancestors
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
            for (i, line) in ctor.body.iter().enumerate() {
                if let Err(e) = parse_stmt_line(line, &known_types) {
                    diags.push(diagnostic(
                        cf,
                        format!("{}:L{}", ctor.id, i + 1),
                        "error",
                        format!("コンストラクタ L{} 構文エラー: {e}", i + 1),
                        None,
                    ));
                }
            }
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
