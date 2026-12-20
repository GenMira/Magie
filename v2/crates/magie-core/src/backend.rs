use crate::ir::{BinOp, ClassFile, Expr, GrimoireProject, MethodDef, PlaneKind, Stmt, UnaryOp};
use crate::parser::{parse_stmt_block, parse_stmt_line};
use std::collections::{HashMap, HashSet};

pub(crate) fn statements(lines: &[String], types: &[String]) -> Result<Vec<Stmt>, String> {
    parse_stmt_block(lines, types).or_else(|_| {
        lines
            .iter()
            .map(|line| parse_stmt_line(line, types))
            .collect()
    })
}

pub(crate) fn ty(name: &str) -> String {
    let name = name.split_whitespace().collect::<String>();
    if let Some(parts) = tuple(&name) {
        return format!(
            "({})",
            parts
                .iter()
                .map(|part| ty(part))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    if let Some((kind, elem)) = collection(&name) {
        return format!("{kind}<{}>", ty(elem));
    }
    match name.rsplit('.').next().unwrap_or(&name) {
        "float" => "double".into(),
        "String" => "string".into(),
        short => short.into(),
    }
}

pub(crate) fn collection(name: &str) -> Option<(&str, &str)> {
    let (kind, elem) = name.split_once('<')?;
    matches!(kind, "List" | "Queue" | "Stack").then_some((kind, elem.strip_suffix('>')?))
}

pub(crate) fn tuple(name: &str) -> Option<Vec<&str>> {
    Some(
        name.strip_prefix('(')?
            .strip_suffix(')')?
            .split(',')
            .map(str::trim)
            .collect(),
    )
}

pub(crate) fn error_slot(name: &str) -> Option<Option<usize>> {
    if name == "err" {
        return Some(None);
    }
    let parts = tuple(name)?;
    (parts.last() == Some(&"err")).then_some(Some(parts.len() - 1))
}

pub(crate) fn return_type(method: &MethodDef) -> String {
    if method.return_types.len() > 1 {
        ty(&format!("({})", method.return_types.join(",")))
    } else {
        ty(&method.return_type)
    }
}

pub(crate) fn annotated(method: &MethodDef, name: &str) -> bool {
    method
        .annotations
        .iter()
        .any(|annotation| annotation == name)
}

pub(crate) fn cacheable(project: &GrimoireProject, method: &MethodDef) -> bool {
    annotated(method, "cache")
        && method.params.iter().all(|param| {
            let name = ty(&param.ty);
            matches!(
                name.as_str(),
                "int" | "double" | "bool" | "string" | "char" | "err"
            ) || class(project, &name).is_some_and(|file| file.kind == PlaneKind::Enum)
        })
}

pub(crate) fn class<'a>(project: &'a GrimoireProject, name: &str) -> Option<&'a ClassFile> {
    let short = name.rsplit('.').next().unwrap_or(name);
    project.files.iter().find(|file| file.class_name == short)
}

pub(crate) fn lineage<'a>(project: &'a GrimoireProject, name: &str) -> Vec<&'a ClassFile> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut next = class(project, name);
    while let Some(file) = next {
        if !seen.insert(&file.class_name) {
            break;
        }
        result.push(file);
        next = file
            .extends
            .as_deref()
            .and_then(|parent| class(project, parent));
    }
    result
}

pub(crate) fn root<'a>(project: &'a GrimoireProject, name: &str) -> Option<&'a str> {
    let chain = lineage(project, name);
    let base = chain.last()?;
    (base.kind == PlaneKind::Class
        && (chain.len() > 1
            || project.files.iter().any(|file| {
                file.extends
                    .as_deref()
                    .and_then(|parent| class(project, parent))
                    .is_some_and(|parent| parent.id == base.id)
            })))
    .then_some(base.class_name.as_str())
}

pub(crate) fn implements(project: &GrimoireProject, concrete: &str, iface: &str) -> bool {
    lineage(project, concrete)
        .iter()
        .any(|file| file.implements.iter().any(|name| ty(name) == iface))
}

pub(crate) fn method<'a>(
    project: &'a GrimoireProject,
    name: &str,
    member: &str,
) -> Option<(&'a ClassFile, &'a MethodDef)> {
    lineage(project, name)
        .into_iter()
        .find_map(|file| Some((file, file.methods.iter().find(|m| m.name == member)?)))
}

pub(crate) fn field_type(project: &GrimoireProject, name: &str, field: &str) -> Option<String> {
    for file in lineage(project, name) {
        if let Some(def) = file.fields.iter().find(|def| def.name == field) {
            return Some(ty(&def.ty));
        }
    }
    project
        .files
        .iter()
        .flat_map(|f| &f.structs)
        .find(|s| s.name == name)?
        .members
        .iter()
        .find(|m| m.name == field)
        .map(|m| ty(&m.ty))
}

pub(crate) fn collection_method(name: &str, member: &str) -> Option<(String, Vec<String>)> {
    let (_, elem) = collection(name)?;
    let elem = elem.to_string();
    Some(match member {
        "add" | "push" => ("void".into(), vec![elem]),
        "contains" => ("bool".into(), vec![elem]),
        "set" => ("void".into(), vec!["int".into(), elem]),
        "get" => (elem, vec!["int".into()]),
        "pop" | "peek" => (format!("({elem},err)"), vec![]),
        "len" => ("int".into(), vec![]),
        "isEmpty" => ("bool".into(), vec![]),
        "reverse" => ("void".into(), vec![]),
        _ => return None,
    })
}

pub(crate) fn common_type(project: &GrimoireProject, left: String, right: String) -> String {
    if left == "nil" || left == right {
        return right;
    }
    if right == "nil" {
        return left;
    }
    if left == "double" || right == "double" {
        return "double".into();
    }
    let right_chain = lineage(project, &right);
    if let Some(base) = lineage(project, &left)
        .into_iter()
        .find(|file| right_chain.contains(file))
    {
        return base.class_name.clone();
    }
    left
}

#[derive(Clone)]
pub(crate) struct Scope<'a> {
    pub project: &'a GrimoireProject,
    pub file: &'a ClassFile,
    pub receiver: Option<&'a str>,
    pub has_self: bool,
    pub locals: HashMap<String, String>,
}

impl<'a> Scope<'a> {
    pub fn new(
        project: &'a GrimoireProject,
        file: &'a ClassFile,
        has_self: bool,
        receiver: Option<&'a str>,
    ) -> Self {
        Self {
            project,
            file,
            receiver,
            has_self,
            locals: HashMap::new(),
        }
    }

    pub fn is_self(&self, name: &str) -> bool {
        self.has_self && (matches!(name, "self" | "this") || self.receiver == Some(name))
    }

    pub fn var_type(&self, name: &str) -> Option<String> {
        if self.is_self(name) {
            return Some(self.file.class_name.clone());
        }
        self.locals.get(name).cloned().or_else(|| {
            self.has_self
                .then(|| field_type(self.project, &self.file.class_name, name))
                .flatten()
        })
    }

    pub fn expr_type(&self, expr: &Expr, expected: Option<&str>) -> String {
        let infer = |expr| self.expr_type(expr, None);
        match expr {
            Expr::IntLit(_) => "int".into(),
            Expr::DoubleLit(_) => "double".into(),
            Expr::BoolLit(_) => "bool".into(),
            Expr::StrLit(_) | Expr::InterpStr(_) => "string".into(),
            Expr::Nil => "nil".into(),
            Expr::Var(name) => self.var_type(name).unwrap_or_else(|| ty(name)),
            Expr::New {
                class_name,
                type_args,
                ..
            } if type_args.is_empty() => ty(class_name),
            Expr::New {
                class_name,
                type_args,
                ..
            } => ty(&format!("{class_name}<{}>", type_args.join(","))),
            Expr::ListLit { elem_ty, items } => {
                let elem = elem_ty
                    .as_ref()
                    .map(|elem| ty(elem))
                    .or_else(|| {
                        expected
                            .and_then(collection)
                            .map(|(_, elem)| elem.to_string())
                    })
                    .or_else(|| {
                        items
                            .iter()
                            .map(infer)
                            .reduce(|a, b| common_type(self.project, a, b))
                    })
                    .unwrap_or_else(|| "int".into());
                format!("List<{elem}>")
            }
            Expr::FieldAccess { object, field } => {
                let object_ty = infer(object);
                if class(self.project, &object_ty).is_some_and(|f| f.kind == PlaneKind::Enum) {
                    object_ty
                } else {
                    field_type(self.project, &object_ty, field).unwrap_or_else(|| "int".into())
                }
            }
            Expr::Index { object, .. } => collection(&infer(object))
                .map_or_else(|| "int".into(), |(_, elem)| elem.to_string()),
            Expr::Unary {
                op: UnaryOp::Not, ..
            } => "bool".into(),
            Expr::Unary { expr, .. } => infer(expr),
            Expr::Binary { op, left, right } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                    if infer(left) == "double" || infer(right) == "double" {
                        "double"
                    } else {
                        "int"
                    }
                    .into()
                }
                _ => "bool".into(),
            },
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                if let Some(expected) = expected {
                    expected.into()
                } else {
                    common_type(self.project, infer(then_expr), infer(else_expr))
                }
            }
            Expr::TryPropagate(inner) => {
                tuple(&infer(inner)).map_or_else(|| "void".into(), |parts| parts[0].to_string())
            }
            Expr::Call { name, .. } => match name.as_str() {
                "err" => "err".into(),
                "println" => "void".into(),
                _ => method(self.project, &self.file.class_name, name)
                    .map_or_else(|| "int".into(), |(_, m)| return_type(m)),
            },
            Expr::MethodCall {
                receiver,
                method: member,
                ..
            } => {
                let recv = infer(receiver);
                collection_method(&recv, member)
                    .map(|(ret, _)| ret)
                    .or_else(|| method(self.project, &recv, member).map(|(_, m)| return_type(m)))
                    .unwrap_or_else(|| "int".into())
            }
        }
    }
}
