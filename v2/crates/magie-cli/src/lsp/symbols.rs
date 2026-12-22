use super::{byte_offset, line_text, source_range, utf16_len, Position, Range, Server, Workspace};
use magie_core::c_gen::collect_all_types;
use magie_core::ir::{ClassFile, Expr, FieldDef, MethodDef, ParamDef, PlaneKind, Stmt, Visibility};
use magie_core::parser::{parse_expr_text, parse_stmt_line};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

const ANNOTATIONS: &[(&str, &str)] = &[
    ("@cache", "同じ引数の結果を再利用します。 Memoize results for repeated arguments."),
    ("@override", "親クラスやインターフェースのシグネチャを検証します。 Require a compatible inherited or interface method."),
    ("@bench", "実行時間を計測します。 Log the method's execution time."),
    ("@trace", "引数と結果を記録します。 Log the arguments and result of each call."),
];

const KEYWORDS: &str = "package import class interface enum extends implements invariant struct public private static func var if else for in while switch case default return break continue new nil true false err println";
const BUILTINS: &str = "int double string bool void List Queue Stack";

pub(super) fn query(
    server: &Server,
    workspace: &Workspace,
    path: &Path,
    position: Position,
    method: &str,
) -> Value {
    let (id, source) = workspace.source(path).unwrap_or_default();
    let line = line_text(source, position.line).unwrap_or_default();
    let offset = byte_offset(line, position.character);
    let context = Context::new(workspace, id, source, position);
    if method == "textDocument/completion" {
        return complete(&context, line, offset, position.line);
    }
    let offset = offset + usize::from(line[offset..].starts_with('@'));
    let start = ident_start(&line[..offset]);
    let end = ident_end(line, offset);
    if start == end {
        return Value::Null;
    }
    let name = &line[start..end];
    let before = &line[..start];
    if before.ends_with('@') {
        let annotation = &line[start - 1..end];
        return if method == "textDocument/hover" {
            ANNOTATIONS
                .iter()
                .find(|(label, _)| *label == annotation)
                .map_or(Value::Null, |(_, doc)| {
                    markdown(format!("`{annotation}`\n\n{doc}"))
                })
        } else {
            Value::Null
        };
    }

    let qualifier = before.trim_end().strip_suffix('.');
    let call = line[end..].trim_start().starts_with('(');
    let symbol = context.symbol(name, qualifier, call);
    match (method, symbol) {
        ("textDocument/hover", Some(symbol)) => markdown(symbol.summary()),
        ("textDocument/definition", Some(symbol)) => symbol
            .location(workspace)
            .and_then(|(id, line)| {
                let path = workspace.path(id)?;
                let (_, source) = workspace.source(path)?;
                Some(json!({
                    "uri": server.uri(path),
                    "range": source_range(source, line.saturating_sub(1))
                }))
            })
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

fn ident_start(text: &str) -> usize {
    text.rfind(|ch| !ident_char(ch)).map_or(0, |offset| {
        offset + text[offset..].chars().next().unwrap().len_utf8()
    })
}

fn ident_end(line: &str, offset: usize) -> usize {
    line[offset..]
        .find(|ch| !ident_char(ch))
        .map_or(line.len(), |length| offset + length)
}

fn markdown(value: String) -> Value {
    json!({ "contents": { "kind": "markdown", "value": value } })
}

struct Context<'a> {
    workspace: &'a Workspace,
    caller: Option<&'a ClassFile>,
    has_self: bool,
    receiver: Option<&'a str>,
    locals: Vec<HashMap<String, String>>,
    known_types: Vec<String>,
}

impl<'a> Context<'a> {
    fn new(workspace: &'a Workspace, file_id: &str, source: &str, position: Position) -> Self {
        let mut context = Self {
            workspace,
            caller: None,
            has_self: false,
            receiver: None,
            locals: vec![HashMap::new()],
            known_types: collect_all_types(&workspace.project),
        };
        let mut lines = source.split_inclusive('\n');
        let line_start = lines
            .by_ref()
            .take(position.line)
            .map(str::len)
            .sum::<usize>();
        let line = lines.next().unwrap_or_default();
        let cursor =
            line_start + byte_offset(line.trim_end_matches(['\r', '\n']), position.character);
        let prefix = &source[..cursor];
        let line_number = position.line.saturating_add(1);

        // Method origins identify the owning class even inside a split source file.
        let method = workspace
            .project
            .files
            .iter()
            .flat_map(|class| class.methods.iter().map(move |method| (class, method)))
            .filter(|(_, method)| {
                method.origin_file.as_deref() == Some(file_id)
                    && method.source_start_line <= line_number
            })
            .max_by_key(|(_, method)| method.source_start_line);
        if let Some((class, method)) = method {
            let body = declaration_body(prefix, method.source_start_line, method.is_expr_body);
            if body.is_some() || method.source_start_line == line_number {
                context.caller = Some(class);
                context.has_self = !method.is_static;
                context.receiver = method.receiver_name.as_deref();
                context.bind_params(&method.params);
                context.read_locals(body.unwrap_or_default());
                return context;
            }
        }
        for class in &workspace.project.files {
            if let Some(loc) = workspace
                .type_locations
                .get(&class.id)
                .filter(|loc| loc.file_id == file_id)
            {
                if loc.line == line_number || declaration_body(prefix, loc.line, false).is_some() {
                    context.caller = Some(class);
                    context.has_self = true;
                    if let Some((line, constructor)) =
                        loc.constructor_line.zip(class.constructor.as_ref())
                    {
                        if let Some(body) = declaration_body(prefix, line, false) {
                            context.bind_params(&constructor.params);
                            context.read_locals(body);
                            return context;
                        }
                    }
                }
            }
        }
        context
    }

    fn bind_params(&mut self, params: &[ParamDef]) {
        for param in params {
            let ty = self.type_name(&param.ty, self.caller);
            self.locals[0].insert(param.name.clone(), ty);
        }
    }

    fn read_locals(&mut self, body: &str) {
        let mut begin = 0;
        let mut brackets = 0usize;
        for (offset, ch) in punctuation(body) {
            match ch {
                '(' | '[' => brackets += 1,
                ')' | ']' => brackets = brackets.saturating_sub(1),
                '\n' | ';' | '{' | '}' if brackets == 0 => {
                    if let Ok(Stmt::VarDecl { ty, vars }) =
                        parse_stmt_line(&body[begin..offset], &self.known_types)
                    {
                        for (name, init) in vars {
                            let ty = if ty == "var" {
                                init.as_ref()
                                    .and_then(|expr| self.expr_type(expr))
                                    .unwrap_or_default()
                            } else {
                                self.type_name(&ty, self.caller)
                            };
                            self.locals.last_mut().unwrap().insert(name, ty);
                        }
                    }
                    begin = offset + 1;
                    match ch {
                        '{' => self.locals.push(HashMap::new()),
                        '}' if self.locals.len() > 1 => {
                            self.locals.pop();
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn find_type(&self, name: &str, context: Option<&ClassFile>) -> Option<&'a ClassFile> {
        let files = &self.workspace.project.files;
        let qualified = |target: &str| {
            let (package, name) = target.rsplit_once('.')?;
            files
                .iter()
                .find(|file| file.package == package && file.class_name == name)
        };
        if name.contains('.') {
            return qualified(name);
        }
        context
            .and_then(|context| {
                files
                    .iter()
                    .find(|file| file.package == context.package && file.class_name == name)
                    .or_else(|| {
                        context
                            .imports
                            .iter()
                            .filter(|import| {
                                !import.is_stdlib && import.target.rsplit('.').next() == Some(name)
                            })
                            .find_map(|import| qualified(&import.target))
                    })
            })
            .or_else(|| files.iter().find(|file| file.class_name == name))
    }

    fn type_name(&self, name: &str, owner: Option<&ClassFile>) -> String {
        self.find_type(name, owner).map_or_else(
            || name.to_owned(),
            |class| format!("{}.{}", class.package, class.class_name),
        )
    }

    fn lineage(&self, class: &'a ClassFile) -> Vec<&'a ClassFile> {
        let mut owners = vec![class];
        while let Some(owner) = owners.last().copied() {
            let Some(parent) = owner
                .extends
                .as_deref()
                .and_then(|name| self.find_type(name, Some(owner)))
            else {
                break;
            };
            if parent.kind != PlaneKind::Class || owners.iter().any(|owner| owner.id == parent.id) {
                break;
            }
            owners.push(parent);
        }
        owners
    }

    fn accessible(&self, owner: &ClassFile, visibility: Visibility) -> bool {
        visibility == Visibility::Public || self.caller.is_some_and(|caller| caller.id == owner.id)
    }

    fn member(
        &self,
        class: &'a ClassFile,
        name: &str,
        static_only: bool,
        call: bool,
    ) -> Option<Symbol<'a>> {
        let owners = self.lineage(class);
        if !call && !static_only {
            if let Some(field) = owners.iter().find_map(|owner| {
                let field = owner.fields.iter().find(|field| field.name == name)?;
                Some(Symbol::Field(owner, field))
            }) {
                return Some(field);
            }
        }
        owners.into_iter().find_map(|owner| {
            let method = owner
                .methods
                .iter()
                .find(|method| method.name == name && (!static_only || method.is_static))?;
            Some(Symbol::Method(owner, method))
        })
    }

    fn variable_type(&self, name: &str) -> Option<String> {
        if self.has_self && (matches!(name, "this" | "self") || self.receiver == Some(name)) {
            return Some(self.type_name(&self.caller?.class_name, self.caller));
        }
        self.locals
            .iter()
            .rev()
            .find_map(|locals| locals.get(name).cloned())
            .or_else(|| {
                let class = self.caller.filter(|_| self.has_self)?;
                let Symbol::Field(owner, field) = self.member(class, name, false, false)? else {
                    return None;
                };
                Some(self.type_name(&field.ty, Some(owner)))
            })
    }

    fn class_expr(&self, expr: &Expr) -> Option<&'a ClassFile> {
        fn path(context: &Context<'_>, expr: &Expr) -> Option<String> {
            match expr {
                Expr::Var(name) if context.variable_type(name).is_none() => Some(name.clone()),
                Expr::FieldAccess { object, field } => {
                    Some(format!("{}.{field}", path(context, object)?))
                }
                _ => None,
            }
        }
        self.find_type(&path(self, expr)?, self.caller)
    }

    fn expr_type(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Var(name) => self.variable_type(name),
            Expr::New {
                class_name,
                type_args,
                ..
            } if type_args.is_empty() => Some(self.type_name(class_name, self.caller)),
            Expr::New {
                class_name,
                type_args,
                ..
            } => Some(format!("{class_name}<{}>", type_args.join(", "))),
            Expr::ListLit { elem_ty, items } => {
                let element = elem_ty
                    .clone()
                    .or_else(|| items.first().and_then(|item| self.expr_type(item)));
                Some(format!("List<{}>", element.unwrap_or_default()))
            }
            Expr::Index { object, .. } => Some(
                self.expr_type(object)?
                    .split_once('<')?
                    .1
                    .strip_suffix('>')?
                    .into(),
            ),
            Expr::FieldAccess { object, field } => {
                let (class, static_only) = self.receiver_class(object)?;
                if class.kind == PlaneKind::Enum && class.enum_variants.contains(field) {
                    return Some(self.type_name(&class.class_name, Some(class)));
                }
                let Symbol::Field(owner, field) = self.member(class, field, static_only, false)?
                else {
                    return None;
                };
                Some(self.type_name(&field.ty, Some(owner)))
            }
            Expr::MethodCall {
                receiver, method, ..
            } => {
                let (class, static_only) = self.receiver_class(receiver)?;
                let Symbol::Method(owner, method) =
                    self.member(class, method, static_only, true)?
                else {
                    return None;
                };
                Some(self.type_name(&method.return_type, Some(owner)))
            }
            Expr::Call { name, .. } => {
                let Symbol::Method(owner, method) = self.member(self.caller?, name, false, true)?
                else {
                    return None;
                };
                Some(self.type_name(&method.return_type, Some(owner)))
            }
            Expr::IntLit(_) => Some("int".into()),
            Expr::DoubleLit(_) => Some("double".into()),
            Expr::BoolLit(_) => Some("bool".into()),
            Expr::StrLit(_) | Expr::InterpStr(_) => Some("string".into()),
            _ => None,
        }
    }

    fn receiver_class(&self, expr: &Expr) -> Option<(&'a ClassFile, bool)> {
        if let Some(class) = self.class_expr(expr) {
            return Some((class, true));
        }
        Some((self.find_type(&self.expr_type(expr)?, self.caller)?, false))
    }

    fn receiver_expr(&self, prefix: &str) -> Option<Expr> {
        let prefix = prefix.trim_end();
        // The receiver follows a statement prefix such as an assignment or a return.
        // Only accept an expression that can appear directly before a postfix dot.
        let starts = std::iter::once(0).chain(prefix.char_indices().filter_map(|(offset, ch)| {
            (!ident_char(ch) && ch != '.').then_some(offset + ch.len_utf8())
        }));
        starts
            .filter_map(|offset| parse_expr_text(&prefix[offset..], &self.known_types).ok())
            .find(|expr| {
                matches!(
                    expr,
                    Expr::Var(_)
                        | Expr::New { .. }
                        | Expr::FieldAccess { .. }
                        | Expr::MethodCall { .. }
                        | Expr::Call { .. }
                        | Expr::Index { .. }
                        | Expr::ListLit { .. }
                )
            })
    }

    fn symbol(&self, name: &str, qualifier: Option<&str>, call: bool) -> Option<Symbol<'a>> {
        if let Some(prefix) = qualifier {
            let expr = self.receiver_expr(prefix)?;
            if let Some((class, static_only)) = self.receiver_class(&expr) {
                return self.member(class, name, static_only, call);
            }
            let path = format!("{}.{name}", prefix.trim().split_whitespace().last()?);
            return self.find_type(&path, self.caller).map(Symbol::Type);
        }
        let member = self
            .caller
            .and_then(|class| self.member(class, name, false, call));
        if call && member.is_some() {
            return member;
        }
        self.find_type(name, self.caller)
            .map(Symbol::Type)
            .or_else(|| {
                if self.locals.iter().any(|scope| scope.contains_key(name)) {
                    None
                } else {
                    member
                }
            })
    }
}

fn declaration_body(prefix: &str, start_line: usize, expression: bool) -> Option<&str> {
    let line_index = start_line.checked_sub(1)?;
    let start = prefix
        .split_inclusive('\n')
        .take(line_index)
        .map(str::len)
        .sum();
    let tail = prefix.get(start..)?;
    let mut depth = 0usize;
    let mut begin = None;
    let mut parentheses = 0usize;
    for (offset, ch) in punctuation(tail) {
        if begin.is_none() {
            match ch {
                '(' => parentheses += 1,
                ')' => parentheses = parentheses.saturating_sub(1),
                '=' if expression && parentheses == 0 && tail[offset..].starts_with("=>") => {
                    let body = tail[offset + 2..].trim_start();
                    let mut depth = 0usize;
                    for (_, ch) in punctuation(body) {
                        match ch {
                            '(' | '[' => depth += 1,
                            ')' | ']' => depth = depth.saturating_sub(1),
                            '\n' | ';' | '}' if depth == 0 => return None,
                            _ => {}
                        }
                    }
                    return Some(body);
                }
                '{' if parentheses == 0 && !expression => {
                    begin = Some(offset + 1);
                    depth = 1;
                }
                '}' | ';' if parentheses == 0 => return None,
                _ => {}
            }
        } else if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return None;
            }
        }
    }
    Some(&tail[begin?..])
}

// Statement delimiters outside comments and quoted strings, with original byte offsets.
fn punctuation(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        while let Some((offset, ch)) = chars.next() {
            match ch {
                '/' if chars.next_if(|(_, next)| *next == '/').is_some() => {
                    while chars.next_if(|(_, next)| *next != '\n').is_some() {}
                }
                '/' if chars.next_if(|(_, next)| *next == '*').is_some() => {
                    while let Some((_, next)) = chars.next() {
                        if next == '*' && chars.next_if(|(_, next)| *next == '/').is_some() {
                            break;
                        }
                    }
                }
                '"' => {
                    while let Some((_, next)) = chars.next_if(|(_, next)| *next != '\n') {
                        match next {
                            '\\' => {
                                chars.next_if(|(_, next)| *next != '\n');
                            }
                            '"' => break,
                            _ => {}
                        }
                    }
                }
                '(' | ')' | '[' | ']' | '{' | '}' | ';' | '\n' | '=' => return Some((offset, ch)),
                _ => {}
            }
        }
        None
    })
}

enum Symbol<'a> {
    Type(&'a ClassFile),
    Field(&'a ClassFile, &'a FieldDef),
    Method(&'a ClassFile, &'a MethodDef),
}

impl<'a> Symbol<'a> {
    fn location(&self, workspace: &'a Workspace) -> Option<(&'a str, usize)> {
        match self {
            Self::Type(class) => {
                if let Some(loc) = workspace.type_locations.get(&class.id) {
                    Some((&loc.file_id, loc.line))
                } else {
                    let method = class.methods.first()?;
                    Some((method.origin_file.as_deref()?, method.source_start_line))
                }
            }
            Self::Field(owner, field) => {
                let loc = workspace.type_locations.get(&owner.id)?;
                let index = owner
                    .fields
                    .iter()
                    .position(|candidate| std::ptr::eq(candidate, *field))?;
                Some((&loc.file_id, *loc.field_lines.get(index)?))
            }
            Self::Method(_, method) => {
                Some((method.origin_file.as_deref()?, method.source_start_line))
            }
        }
    }

    fn summary(&self) -> String {
        match self {
            Self::Type(class) => code_block(&type_summary(class)),
            Self::Field(owner, field) => format!(
                "{}\n\nDeclared in `{}.{}`.",
                code_block(&field_signature(field)),
                owner.package,
                owner.class_name
            ),
            Self::Method(owner, method) => code_block(&method_signature(owner, method)),
        }
    }
}

fn code_block(text: &str) -> String {
    format!("```magie\n{text}\n```")
}

fn visibility_name(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Public => "public",
        Visibility::Private => "private",
    }
}

fn field_signature(field: &FieldDef) -> String {
    format!(
        "{} {} {}",
        visibility_name(field.visibility),
        field.ty,
        field.name
    )
}

fn method_signature(owner: &ClassFile, method: &MethodDef) -> String {
    let mut signature = String::new();
    for annotation in &method.annotations {
        writeln!(signature, "@{annotation}").unwrap();
    }
    write!(signature, "{} func ", visibility_name(method.visibility)).unwrap();
    if let Some(receiver) = &method.receiver_name {
        write!(signature, "({} {receiver}) ", owner.class_name).unwrap();
    }
    let params = method
        .params
        .iter()
        .map(|param| format!("{} {}", param.ty, param.name))
        .collect::<Vec<_>>();
    write!(signature, "{}({})", method.name, params.join(", ")).unwrap();
    if !method.return_type.is_empty()
        && (method.return_type != "void" || !method.return_types.is_empty())
    {
        write!(signature, " {}", method.return_type).unwrap();
    }
    signature
}

fn type_summary(class: &ClassFile) -> String {
    let kind = match class.kind {
        PlaneKind::Class => "class",
        PlaneKind::Interface => "interface",
        PlaneKind::Enum => "enum",
    };
    let mut summary = format!("{kind} {}", class.class_name);
    if let Some(parent) = &class.extends {
        write!(summary, " extends {parent}").unwrap();
    }
    if !class.implements.is_empty() {
        write!(summary, " implements {}", class.implements.join(", ")).unwrap();
    }
    summary.push_str(" {\n");
    for invariant in &class.invariants {
        writeln!(summary, "    invariant {}", invariant.expr).unwrap();
    }
    for field in &class.fields {
        writeln!(summary, "    {}", field_signature(field)).unwrap();
    }
    for method in &class.methods {
        for line in method_signature(class, method).lines() {
            writeln!(summary, "    {line}").unwrap();
        }
    }
    for variant in &class.enum_variants {
        writeln!(summary, "    {variant},").unwrap();
    }
    summary.push('}');
    summary
}

fn complete(context: &Context<'_>, text: &str, offset: usize, line: usize) -> Value {
    let before = &text[..offset];
    let start = ident_start(before);
    let prefix = &before[start..];
    let qualifier = &before[..start];
    if let Some(before_at) = qualifier.strip_suffix('@') {
        let range = Range::on_line(
            line,
            utf16_len(before_at),
            utf16_len(&text[..ident_end(text, offset)]),
        );
        return json!(ANNOTATIONS
            .iter()
            .filter(|(label, _)| label[1..].starts_with(prefix))
            .map(|(label, doc)| {
                json!({
                    "label": label, "kind": 14,
                    "documentation": doc,
                    "textEdit": { "range": range, "newText": label }
                })
            })
            .collect::<Vec<_>>());
    }
    if let Some(receiver) = qualifier.trim_end().strip_suffix('.') {
        return json!(context
            .receiver_expr(receiver)
            .map_or_else(Vec::new, |expr| {
                member_completion(context, &expr, prefix)
            }));
    }

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for (labels, kind) in [(KEYWORDS, 14), (BUILTINS, 25)] {
        for label in labels.split_whitespace() {
            seen.insert(label);
            items.push(json!({ "label": label, "kind": kind }));
        }
    }
    for class in &context.workspace.project.files {
        let kind = match class.kind {
            PlaneKind::Class => 7,
            PlaneKind::Interface => 8,
            PlaneKind::Enum => 13,
        };
        if seen.insert(&class.class_name) {
            items.push(json!({ "label": class.class_name, "kind": kind }));
        }
    }
    json!(items)
}

fn member_completion(context: &Context<'_>, expr: &Expr, prefix: &str) -> Vec<Value> {
    if let Some(ty) = context.expr_type(expr) {
        if let Some((collection, _)) = ty.split_once('<') {
            let methods: &[&str] = match collection {
                "List" => &[
                    "add(x)",
                    "get(i)",
                    "set(i, x)",
                    "pop()",
                    "len()",
                    "isEmpty()",
                    "reverse()",
                    "contains(x)",
                ],
                "Queue" | "Stack" => &["push(x)", "pop()", "peek()", "len()", "isEmpty()"],
                _ => &[],
            };
            return methods
                .iter()
                .filter(|label| label.starts_with(prefix))
                .map(|label| {
                    let (name, _) = label.split_once('(').unwrap();
                    json!({ "label": label, "kind": 2, "insertText": format!("{name}()") })
                })
                .collect();
        }
    }

    let Some((class, static_only)) = context.receiver_class(expr) else {
        return Vec::new();
    };
    if class.kind == PlaneKind::Enum && static_only {
        return class
            .enum_variants
            .iter()
            .filter(|name| name.starts_with(prefix))
            .map(|name| json!({ "label": name, "kind": 20 }))
            .collect();
    }
    let mut items = Vec::new();
    let mut fields = HashSet::new();
    let mut methods = HashSet::new();
    for owner in context.lineage(class) {
        if !static_only {
            for field in &owner.fields {
                if fields.insert(&field.name)
                    && field.name.starts_with(prefix)
                    && context.accessible(owner, field.visibility)
                {
                    items.push(
                        json!({ "label": field.name, "kind": 5, "detail": field_signature(field) }),
                    );
                }
            }
        }
        for method in &owner.methods {
            if (!static_only || method.is_static)
                && methods.insert(&method.name)
                && method.name.starts_with(prefix)
                && context.accessible(owner, method.visibility)
            {
                items.push(json!({ "label": method.name, "kind": 2, "detail": method_signature(owner, method) }));
            }
        }
    }
    items
}
