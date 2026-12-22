use crate::ir::{
    BinOp, ClassFile, Expr, FieldDef, GrimoireProject, MethodDef, PlaneKind, Stmt, StructDef,
    UnaryOp,
};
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

pub(crate) fn find_type<'a>(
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

pub(crate) fn ancestors<'a>(project: &'a GrimoireProject, cf: &'a ClassFile) -> Vec<&'a ClassFile> {
    let mut ancestors = Vec::new();
    let mut seen = HashSet::from([(&cf.package, &cf.class_name)]);
    let mut current = cf;
    while let Some(parent) = current
        .extends
        .as_deref()
        .and_then(|name| find_type(project, current, name))
    {
        if parent.kind != PlaneKind::Class || !seen.insert((&parent.package, &parent.class_name)) {
            break;
        }
        ancestors.push(parent);
        current = parent;
    }
    ancestors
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
    package_aware: bool,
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
            package_aware: false,
        }
    }

    pub fn for_visibility(
        project: &'a GrimoireProject,
        file: &'a ClassFile,
        has_self: bool,
        receiver: Option<&'a str>,
    ) -> Self {
        let mut scope = Self::new(project, file, has_self, receiver);
        scope.package_aware = true;
        scope
    }

    pub fn type_name(&self, name: &str) -> String {
        self.type_in(self.file, name)
    }

    fn type_in(&self, context: &ClassFile, name: &str) -> String {
        if !self.package_aware {
            return ty(name);
        }
        let name = name.split_whitespace().collect::<String>();
        if let Some(parts) = tuple(&name) {
            let parts = parts
                .iter()
                .map(|part| self.type_in(context, part))
                .collect::<Vec<_>>();
            return format!("({})", parts.join(","));
        }
        if let Some((kind, elem)) = collection(&name) {
            return format!("{kind}<{}>", self.type_in(context, elem));
        }
        if let Some((owner, def)) = self.struct_type(context, &name) {
            return format!("{}.{}.{}", owner.package, owner.class_name, def.name);
        }
        if let Some(class) = find_type(self.project, context, &name) {
            return format!("{}.{}", class.package, class.class_name);
        }
        if name.contains('.') {
            name
        } else {
            ty(&name)
        }
    }

    fn struct_type(
        &self,
        context: &ClassFile,
        name: &str,
    ) -> Option<(&'a ClassFile, &'a StructDef)> {
        if let Some((owner, name)) = name.rsplit_once('.') {
            let owner = find_type(self.project, context, owner)?;
            return Some((owner, owner.structs.iter().find(|def| def.name == name)?));
        }
        let member = |owner: &'a ClassFile| {
            Some((owner, owner.structs.iter().find(|def| def.name == name)?))
        };
        let context = find_type(
            self.project,
            context,
            &format!("{}.{}", context.package, context.class_name),
        )?;
        std::iter::once(context)
            .chain(ancestors(self.project, context))
            .find_map(member)
            .or_else(|| {
                find_type(self.project, context, name)
                    .is_none()
                    .then(|| self.project.files.iter().find_map(member))
                    .flatten()
            })
    }

    fn hierarchy(&self, name: &str) -> impl Iterator<Item = &'a ClassFile> {
        let class = find_type(self.project, self.file, name);
        class
            .into_iter()
            .flat_map(|class| std::iter::once(class).chain(ancestors(self.project, class)))
    }

    pub fn field_owner(&self, target: &str, name: &str) -> Option<(&'a ClassFile, &'a FieldDef)> {
        self.hierarchy(target)
            .find_map(|owner| Some((owner, owner.fields.iter().find(|field| field.name == name)?)))
    }

    pub fn method_owner(&self, target: &str, name: &str) -> Option<(&'a ClassFile, &'a MethodDef)> {
        if self.package_aware {
            self.hierarchy(target).find_map(|owner| {
                Some((
                    owner,
                    owner.methods.iter().find(|method| method.name == name)?,
                ))
            })
        } else {
            method(self.project, target, name)
        }
    }

    fn field_type(&self, target: &str, name: &str) -> Option<String> {
        if !self.package_aware {
            return field_type(self.project, target, name);
        }
        if let Some((owner, field)) = self.field_owner(target, name) {
            return Some(self.type_in(owner, &field.ty));
        }
        let (owner, def) = self.struct_type(self.file, target)?;
        let member = def.members.iter().find(|member| member.name == name)?;
        Some(self.type_in(owner, &member.ty))
    }

    fn method_type(&self, target: &str, name: &str) -> Option<String> {
        let (owner, method) = self.method_owner(target, name)?;
        if self.package_aware {
            if method.return_types.len() > 1 {
                Some(self.type_in(owner, &format!("({})", method.return_types.join(","))))
            } else {
                Some(self.type_in(owner, &method.return_type))
            }
        } else {
            Some(return_type(method))
        }
    }

    fn common_type(&self, left: String, right: String) -> String {
        if !self.package_aware {
            return common_type(self.project, left, right);
        }
        if left == "nil" || left == right {
            return right;
        }
        if right == "nil" {
            return left;
        }
        if left == "double" || right == "double" {
            return "double".into();
        }
        let right_chain: HashSet<_> = self
            .hierarchy(&right)
            .map(|c| (&c.package, &c.class_name))
            .collect();
        self.hierarchy(&left)
            .find(|c| right_chain.contains(&(&c.package, &c.class_name)))
            .map_or(left, |c| format!("{}.{}", c.package, c.class_name))
    }

    fn static_type(&self, expr: &Expr) -> Option<String> {
        fn path(scope: &Scope<'_>, expr: &Expr) -> Option<String> {
            match expr {
                Expr::Var(name) if scope.var_type(name).is_none() => Some(name.clone()),
                Expr::FieldAccess { object, field } => {
                    Some(format!("{}.{field}", path(scope, object)?))
                }
                _ => None,
            }
        }
        let path = path(self, expr)?;
        path.rsplit_once('.')?;
        let class = find_type(self.project, self.file, &path)?;
        Some(format!("{}.{}", class.package, class.class_name))
    }

    pub fn is_self(&self, name: &str) -> bool {
        self.has_self && (matches!(name, "self" | "this") || self.receiver == Some(name))
    }

    pub fn var_type(&self, name: &str) -> Option<String> {
        if self.is_self(name) {
            return Some(self.type_name(&self.file.class_name));
        }
        self.locals.get(name).cloned().or_else(|| {
            self.has_self
                .then(|| self.field_type(&self.type_name(&self.file.class_name), name))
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
            Expr::Var(name) => self.var_type(name).unwrap_or_else(|| self.type_name(name)),
            Expr::New {
                class_name,
                type_args,
                ..
            } if type_args.is_empty() => self.type_name(class_name),
            Expr::New {
                class_name,
                type_args,
                ..
            } => self.type_name(&format!("{class_name}<{}>", type_args.join(","))),
            Expr::ListLit { elem_ty, items } => {
                let elem = elem_ty
                    .as_ref()
                    .map(|elem| self.type_name(elem))
                    .or_else(|| {
                        expected
                            .and_then(collection)
                            .map(|(_, elem)| elem.to_string())
                    })
                    .or_else(|| {
                        items
                            .iter()
                            .map(infer)
                            .reduce(|a, b| self.common_type(a, b))
                    })
                    .unwrap_or_else(|| "int".into());
                format!("List<{elem}>")
            }
            Expr::FieldAccess { object, field } => {
                if self.package_aware {
                    if let Some(ty) = self.static_type(expr) {
                        return ty;
                    }
                }
                let object_ty = infer(object);
                let target = if self.package_aware {
                    find_type(self.project, self.file, &object_ty)
                } else {
                    class(self.project, &object_ty)
                };
                if target.is_some_and(|f| f.kind == PlaneKind::Enum) {
                    object_ty
                } else {
                    self.field_type(&object_ty, field)
                        .unwrap_or_else(|| "int".into())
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
                    self.common_type(infer(then_expr), infer(else_expr))
                }
            }
            Expr::TryPropagate(inner) => {
                tuple(&infer(inner)).map_or_else(|| "void".into(), |parts| parts[0].to_string())
            }
            Expr::Call { name, .. } => match name.as_str() {
                "err" => "err".into(),
                "println" => "void".into(),
                _ => self
                    .method_type(&self.type_name(&self.file.class_name), name)
                    .unwrap_or_else(|| "int".into()),
            },
            Expr::MethodCall {
                receiver,
                method: member,
                ..
            } => {
                let recv = infer(receiver);
                collection_method(&recv, member)
                    .map(|(ret, _)| ret)
                    .or_else(|| self.method_type(&recv, member))
                    .unwrap_or_else(|| "int".into())
            }
        }
    }
}
