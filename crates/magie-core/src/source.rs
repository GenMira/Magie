//! Load and format complete `.magie` source files.

use crate::c_gen::collect_all_types;
use crate::check::Diagnostic;
use crate::ir::{
    BinOp, ClassFile, ConstructorDef, FieldDef, GrimoireProject, ImportEntry, InvariantDef,
    PlaneKind, StructDef, StructMember, Visibility,
};
use crate::parser::{
    analyze_body, format_body, format_methods_buffer, parse_expr_text, parse_methods_buffer,
    tokenize, Parsed, Parser, SourceLines, Tok, Token,
};
use serde::Serialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct LoadedProject {
    pub project: GrimoireProject,
    pub diagnostics: Vec<Diagnostic>,
}

/// Source locations for a declared type, with 1-based lines in its original file.
#[derive(Debug)]
pub struct TypeLocation {
    pub file_id: String,
    pub line: usize,
    /// In the same order as the type's fields.
    pub field_lines: Vec<usize>,
    pub constructor_line: Option<usize>,
}

struct PendingMethod<'a> {
    source: &'a str,
    line: usize,
    signature_line: usize,
    name: String,
    receiver: Option<String>,
}

struct Plane<'a> {
    class: ClassFile,
    line: usize,
    field_lines: Vec<usize>,
    constructor_line: Option<usize>,
    methods: Vec<PendingMethod<'a>>,
    expressions: Vec<(String, usize)>,
}

struct SourceFile<'a> {
    id: &'a str,
    package: String,
    imports: Vec<ImportEntry>,
    planes: Vec<Plane<'a>>,
    functions: Vec<PendingMethod<'a>>,
}

struct FileParser<'a, 'tokens> {
    parser: Parser<'tokens>,
    tokens: &'tokens [Token],
    text: &'a str,
    lines: SourceLines<'a>,
    file_id: &'a str,
}

fn empty_class(id: String, package: &str, name: String, kind: PlaneKind) -> ClassFile {
    ClassFile {
        id,
        package: package.into(),
        class_name: name,
        kind,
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
        methods: Vec::new(),
    }
}

fn error(file_id: &str, zone_id: impl Into<String>, line: usize, message: String) -> Diagnostic {
    Diagnostic {
        file_id: file_id.into(),
        zone_id: zone_id.into(),
        severity: "error".into(),
        message,
        line: Some(line),
    }
}

fn merge_imports(class: &mut ClassFile, imports: &[ImportEntry]) {
    for imp in imports {
        if !class
            .imports
            .iter()
            .any(|existing| existing.target == imp.target)
        {
            class.imports.push(imp.clone());
        }
    }
}

impl<'a, 'tokens> FileParser<'a, 'tokens> {
    fn parse(&mut self, diagnostics: &mut Vec<Diagnostic>) -> SourceFile<'a> {
        let mut file = SourceFile {
            id: self.file_id,
            package: "app".into(),
            imports: Vec::new(),
            planes: Vec::new(),
            functions: Vec::new(),
        };
        self.parser.separators();
        let mut package_seen = false;
        while *self.parser.peek() != Tok::Eof {
            let start = self.parser.pos;
            let parsed = self.declaration(&mut file, &mut package_seen);
            if let Err(e) = parsed {
                let line = self.lines.line(e.at);
                diagnostics.push(error(
                    self.file_id,
                    format!("file:L{line}"),
                    line,
                    e.message,
                ));
                if self.parser.pos == start {
                    self.parser.bump();
                }
                // Keep an already reached declaration available for the next iteration.
                while !matches!(self.parser.peek(), Tok::Eof | Tok::Newline | Tok::Semi)
                    && !self.at_declaration()
                {
                    self.parser.bump();
                }
            }
            self.parser.separators();
        }

        for (index, plane) in file.planes.iter_mut().enumerate() {
            plane.class.package.clone_from(&file.package);
            if index > 0 {
                plane.class.id = format!("{}#{}", file.id, plane.class.class_name);
            }
            merge_imports(&mut plane.class, &file.imports);
        }
        file
    }

    fn at_declaration(&self) -> bool {
        matches!(self.parser.peek(), Tok::At)
            || [
                "class",
                "interface",
                "enum",
                "package",
                "import",
                "func",
                "public",
                "private",
                "static",
            ]
            .iter()
            .any(|word| self.parser.at_word(word))
    }

    fn declaration(&mut self, file: &mut SourceFile<'a>, package_seen: &mut bool) -> Parsed<()> {
        if self.parser.eat_word("package") {
            if *package_seen {
                return Err(self.parser.error("Duplicate package declaration"));
            }
            file.package = self.parser.qualified_name()?;
            *package_seen = true;
        } else if self.parser.eat_word("import") {
            let is_stdlib = self.parser.eat(Tok::Binary(BinOp::Lt));
            let target = if is_stdlib {
                let mut header = String::new();
                while !matches!(
                    self.parser.peek(),
                    Tok::Binary(BinOp::Gt) | Tok::Newline | Tok::Semi | Tok::Eof
                ) {
                    let token = self.parser.bump();
                    header.push_str(&self.text[token.start..token.end]);
                }
                self.parser.expect(Tok::Binary(BinOp::Gt))?;
                if header.is_empty() {
                    return Err(self.parser.error("Expected a header name in import"));
                }
                format!("<{header}>")
            } else {
                self.parser.qualified_name()?
            };
            if !file.imports.iter().any(|imp| imp.target == target) {
                file.imports.push(ImportEntry {
                    id: format!("imp:{target}"),
                    target,
                    is_stdlib,
                });
            }
        } else if self.parser.at_word("class")
            || self.parser.at_word("interface")
            || self.parser.at_word("enum")
        {
            file.planes.push(self.plane()?);
        } else {
            file.functions.push(self.method(None, PlaneKind::Class)?);
        }
        Ok(())
    }

    fn plane(&mut self) -> Parsed<Plane<'a>> {
        let token = self.parser.bump();
        let line = self.lines.line(token.start);
        let kind = match &self.text[token.start..token.end] {
            "class" => PlaneKind::Class,
            "interface" => PlaneKind::Interface,
            _ => PlaneKind::Enum,
        };
        let mut class = empty_class(self.file_id.into(), "", self.parser.ident()?, kind);
        self.parser.newlines();
        if kind == PlaneKind::Class {
            if self.parser.eat_word("extends") {
                class.extends = Some(self.parser.qualified_name()?);
                self.parser.newlines();
            }
            if self.parser.eat_word("implements") {
                loop {
                    class.implements.push(self.parser.qualified_name()?);
                    if !self.parser.eat(Tok::Comma) {
                        break;
                    }
                    self.parser.newlines();
                }
            }
        }
        self.parser.newlines();
        self.parser.expect(Tok::LBrace)?;
        self.parser.separators();
        let mut plane = Plane {
            class,
            line,
            field_lines: Vec::new(),
            constructor_line: None,
            methods: Vec::new(),
            expressions: Vec::new(),
        };
        while !self.parser.eat(Tok::RBrace) {
            match kind {
                PlaneKind::Enum => {
                    plane.class.enum_variants.push(self.parser.ident()?);
                    self.parser.newlines();
                    if !self.parser.eat(Tok::Comma) {
                        self.parser.expect(Tok::RBrace)?;
                        break;
                    }
                }
                PlaneKind::Interface => plane.methods.push(self.method(None, kind)?),
                PlaneKind::Class => self.class_member(&mut plane)?,
            }
            self.parser.separators();
        }
        Ok(plane)
    }

    fn class_member(&mut self, plane: &mut Plane<'a>) -> Parsed<()> {
        let class = &mut plane.class;
        let start = self.parser.token().start;
        let line = self.lines.line(start);
        if self.parser.eat_word("invariant") {
            let id = format!("inv:{}", class.invariants.len() + 1);
            let expr = self.expression_source().to_owned();
            self.require_member_end()?;
            class.invariants.push(InvariantDef {
                id: id.clone(),
                message: expr.clone(),
                expr,
            });
            plane.expressions.push((id, line));
        } else if self.parser.eat_word("struct") {
            let name = self.parser.ident()?;
            self.parser.newlines();
            self.parser.expect(Tok::LBrace)?;
            let id = format!("moon:{name}");
            let mut members = Vec::new();
            self.parser.separators();
            while !self.parser.eat(Tok::RBrace) {
                let line = self.lines.line(self.parser.token().start);
                let member = self.member()?;
                if member.default_expr.is_some() {
                    plane
                        .expressions
                        .push((format!("{id}:{}", member.name), line));
                }
                members.push(member);
                self.parser.separators();
            }
            class.structs.push(StructDef { id, name, members });
        } else if self.parser.eat_word("new") {
            let name = self.parser.ident()?;
            if name != class.class_name || class.constructor.is_some() {
                return Err(self
                    .parser
                    .error(format!("Unexpected constructor `{name}`")));
            }
            self.parser.expect(Tok::LParen)?;
            let params = self.parser.params()?;
            self.parser.newlines();
            let tokens = self.block_tokens()?;
            let (body, line_map) = self.lines.block_body(tokens);
            class.constructor = Some(ConstructorDef {
                id: format!("ctor:{name}"),
                params,
                body,
                origin_file: Some(self.file_id.into()),
                line_map,
            });
            plane.constructor_line = Some(line);
        } else {
            let visibility = if self.parser.eat_word("public") {
                Visibility::Public
            } else {
                self.parser.eat_word("private");
                Visibility::Private
            };
            if self.parser.at_word("func")
                || self.parser.at_word("static")
                || *self.parser.peek() == Tok::At
            {
                // Rewind the optional visibility so the shared method parser sees the full header.
                if self.parser.token().start != start {
                    self.parser.pos -= 1;
                }
                plane
                    .methods
                    .push(self.method(Some(&class.class_name), PlaneKind::Class)?);
            } else {
                let member = self.member()?;
                let id = format!("fld:{}", member.name);
                if member.default_expr.is_some() {
                    plane.expressions.push((id.clone(), line));
                }
                class.fields.push(FieldDef {
                    id,
                    name: member.name,
                    ty: member.ty,
                    visibility,
                    default_expr: member.default_expr,
                });
                plane.field_lines.push(line);
            }
        }
        Ok(())
    }

    fn member(&mut self) -> Parsed<StructMember> {
        let ty = self.parser.ty()?;
        let name = self.parser.ident()?;
        let default_expr = self
            .parser
            .eat(Tok::Assign)
            .then(|| self.expression_source().to_owned());
        self.require_member_end()?;
        Ok(StructMember {
            ty,
            name,
            default_expr,
        })
    }

    fn require_member_end(&self) -> Parsed<()> {
        if matches!(self.parser.peek(), Tok::Newline | Tok::Semi | Tok::RBrace) {
            Ok(())
        } else {
            Err(self
                .parser
                .error("Expected a newline, ';', or '}' after the declaration"))
        }
    }

    fn method(&mut self, class: Option<&str>, kind: PlaneKind) -> Parsed<PendingMethod<'a>> {
        let start = self.parser.token().start;
        let (method, receiver) = self.parser.header(class, kind, &self.lines)?;
        let signature_end = self.parser.pos;
        self.parser.newlines();
        if self.parser.eat(Tok::Arrow) {
            let after_arrow = self.parser.pos;
            self.parser.newlines();
            if self.at_declaration() {
                self.parser.pos = after_arrow;
            } else {
                self.expression_source();
            }
        } else if *self.parser.peek() == Tok::LBrace {
            self.block_tokens()?;
        } else {
            self.parser.pos = signature_end;
        }
        let end = self.tokens[self.parser.pos - 1].end;
        Ok(PendingMethod {
            source: &self.text[start..end],
            line: self.lines.line(start),
            signature_line: method.source_start_line,
            name: method.name,
            receiver,
        })
    }

    fn block_tokens(&mut self) -> Parsed<&'tokens [Token]> {
        let at = self.parser.token().start;
        self.parser.expect(Tok::LBrace)?;
        let start = self.parser.pos;
        let mut depth = 1;
        loop {
            match self.parser.peek() {
                Tok::Eof => {
                    return Err(crate::parser::ParseError {
                        at,
                        message: "Unclosed block".into(),
                    });
                }
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.parser.pos;
                        self.parser.bump();
                        return Ok(&self.tokens[start..end]);
                    }
                }
                _ => {}
            }
            self.parser.bump();
        }
    }

    fn expression_source(&mut self) -> &'a str {
        let start = self.parser.pos;
        let mut depth = 0usize;
        loop {
            match self.parser.peek() {
                Tok::RBrace | Tok::Semi | Tok::Eof => break,
                Tok::Newline if depth == 0 => break,
                Tok::LParen | Tok::LBracket => depth += 1,
                Tok::RParen | Tok::RBracket => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.parser.bump();
        }
        if self.parser.pos == start {
            ""
        } else {
            &self.text[self.tokens[start].start..self.tokens[self.parser.pos - 1].end]
        }
    }
}

fn parse_file<'a>(id: &'a str, text: &'a str, diagnostics: &mut Vec<Diagnostic>) -> SourceFile<'a> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let tokens = tokenize(text);
    FileParser {
        parser: Parser::new(&tokens, &[]),
        tokens: &tokens,
        text,
        lines: SourceLines::new(text),
        file_id: id,
    }
    .parse(diagnostics)
}

fn type_index(project: &GrimoireProject, package: &str, name: &str) -> Option<usize> {
    project
        .files
        .iter()
        .position(|class| class.package == package && class.class_name == name)
}

fn attach_method(
    class: &mut ClassFile,
    file_id: &str,
    pending: &PendingMethod<'_>,
    known_types: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let receiver = pending.receiver.as_deref().unwrap_or(&class.class_name);
    let parsed = parse_methods_buffer(pending.source, receiver, class.kind, known_types);
    let offset = pending.line - 1;
    for e in parsed.errors {
        diagnostics.push(error(file_id, e.zone_id, e.line + offset, e.message));
    }
    for mut method in parsed.methods {
        if class
            .methods
            .iter()
            .any(|existing| existing.name == method.name)
        {
            diagnostics.push(error(
                file_id,
                &method.id,
                pending.signature_line,
                format!(
                    "クラス `{}` にメソッド `{}` が重複しています",
                    class.class_name, method.name
                ),
            ));
            continue;
        }
        method.origin_file = Some(file_id.into());
        method.source_start_line += offset;
        method.line_map.iter_mut().for_each(|line| *line += offset);
        method
            .parse_errors
            .iter_mut()
            .for_each(|e| e.line += offset);
        class.methods.push(method);
    }
}

fn static_class(project: &mut GrimoireProject, file: &SourceFile<'_>) -> usize {
    let has_main = file
        .functions
        .iter()
        .any(|func| func.receiver.is_none() && func.name == "main");
    let mut name = if has_main {
        "Main".into()
    } else {
        let stem = Path::new(file.id)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Functions");
        let mut name = String::new();
        for ch in stem.chars() {
            if name.is_empty() && !ch.is_alphabetic() && ch != '_' {
                name.push('_');
            }
            name.push(if ch.is_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            });
        }
        if Parser::new(&tokenize(&name), &[]).ident().is_err() {
            name.push_str("_Functions");
        }
        name
    };
    let base = name.clone();
    let mut suffix = 2;
    while let Some(index) = type_index(project, &file.package, &name) {
        let existing = &project.files[index];
        if existing.kind == PlaneKind::Class
            && (has_main
                || existing.id == file.id
                || file.planes.iter().any(|p| p.class.id == existing.id))
        {
            return index;
        }
        name = format!("{base}_{suffix}");
        suffix += 1;
    }
    let id = if file.planes.is_empty() {
        file.id.into()
    } else {
        format!("{}#{name}", file.id)
    };
    let mut class = empty_class(id, &file.package, name, PlaneKind::Class);
    merge_imports(&mut class, &file.imports);
    project.files.push(class);
    project.files.len() - 1
}

fn external_target(
    project: &GrimoireProject,
    package: &str,
    receiver: &str,
) -> Result<usize, String> {
    let (specified_package, name) = receiver.rsplit_once('.').unwrap_or((package, receiver));
    if specified_package == package {
        if let Some(index) = type_index(project, package, name) {
            return if project.files[index].kind == PlaneKind::Class {
                Ok(index)
            } else {
                Err(format!(
                    "外部メソッドの対象 `{name}` はクラスではありません"
                ))
            };
        }
    }
    if let Some(class) = project.files.iter().find(|class| {
        class.class_name == name
            && class.package != package
            && (specified_package == package || class.package == specified_package)
    }) {
        let target_pkg = &class.package;
        return Err(format!(
            "別パッケージ `{target_pkg}` のクラス `{name}` には外部メソッドを追加できません（同一パッケージ内のみ許可）"
        ));
    }
    Err(format!(
        "外部メソッドの対象クラス `{name}` が見つかりません"
    ))
}

fn validate_declarations(
    class: &mut ClassFile,
    file_id: &str,
    expressions: &[(String, usize)],
    known_types: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) {
    for invariant in &mut class.invariants {
        let tokens = tokenize(&invariant.expr);
        let mut parser = Parser::new(&tokens, known_types);
        let result = parser.expr().and_then(|_| {
            if parser.eat(Tok::Colon) {
                let colon = tokens[parser.pos - 1].start;
                let Tok::Str(message) = &parser.token().kind else {
                    return Err(parser.error("Expected an invariant message string"));
                };
                let message = message.clone();
                parser.bump();
                parser.expect(Tok::Eof)?;
                Ok(Some((colon, message)))
            } else {
                parser.expect(Tok::Eof)?;
                Ok(None)
            }
        });
        match result {
            Ok(Some((colon, message))) => {
                invariant.expr.truncate(colon);
                invariant.expr = invariant.expr.trim_end().into();
                invariant.message = message;
            }
            Ok(None) => {}
            Err(e) => {
                if let Some((id, line)) = expressions.iter().find(|(id, _)| id == &invariant.id) {
                    diagnostics.push(error(
                        file_id,
                        id,
                        line + SourceLines::new(&invariant.expr).line(e.at) - 1,
                        format!("不変条件の構文エラー: {}", e.message),
                    ));
                }
            }
        }
    }

    let defaults = class
        .fields
        .iter()
        .filter_map(|field| Some((field.id.clone(), field.default_expr.as_deref()?)))
        .chain(class.structs.iter().flat_map(|def| {
            def.members.iter().filter_map(|member| {
                Some((
                    format!("{}:{}", def.id, member.name),
                    member.default_expr.as_deref()?,
                ))
            })
        }));
    for (zone, expr) in defaults {
        if let Err(message) = parse_expr_text(expr, known_types) {
            if let Some((_, line)) = expressions.iter().find(|(id, _)| id == &zone) {
                diagnostics.push(error(file_id, zone, *line, message));
            }
        }
    }
    if let Some(ctor) = &class.constructor {
        let analysis = analyze_body(&ctor.id, &ctor.body, &ctor.line_map, known_types);
        for e in analysis.errors {
            diagnostics.push(error(file_id, e.zone_id, e.line, e.message));
        }
    }
}

/// Loads declarations first, then parses bodies with the complete project's type names.
pub fn load_project_from_sources(project_name: &str, files: &[(String, String)]) -> LoadedProject {
    load_sources(project_name, files, None)
}

/// Loads sources with type and member declaration locations, keyed by plane ID.
pub fn load_project_from_sources_with_locations(
    project_name: &str,
    files: &[(String, String)],
) -> (LoadedProject, HashMap<String, TypeLocation>) {
    let mut locations = HashMap::new();
    let loaded = load_sources(project_name, files, Some(&mut locations));
    (loaded, locations)
}

fn load_sources(
    project_name: &str,
    files: &[(String, String)],
    locations: Option<&mut HashMap<String, TypeLocation>>,
) -> LoadedProject {
    let mut diagnostics = Vec::new();
    let parsed: Vec<_> = files
        .iter()
        .map(|(id, source)| parse_file(id, source, &mut diagnostics))
        .collect();
    let mut project = GrimoireProject {
        name: project_name.into(),
        entry_class: "Main".into(),
        files: Vec::new(),
    };
    let mut classes = Vec::new();
    for file in &parsed {
        for plane in &file.planes {
            if type_index(&project, &file.package, &plane.class.class_name).is_some() {
                diagnostics.push(error(
                    file.id,
                    "type",
                    plane.line,
                    format!(
                        "型 `{}.{}` が重複しています",
                        file.package, plane.class.class_name
                    ),
                ));
                continue;
            }
            classes.push((file.id, plane));
            project.files.push(plane.class.clone());
        }
    }
    let static_classes: Vec<_> = parsed
        .iter()
        .map(|file| {
            file.functions
                .iter()
                .any(|func| func.receiver.is_none())
                .then(|| static_class(&mut project, file))
        })
        .collect();
    let known_types = collect_all_types(&project);
    if let Some(locations) = locations {
        locations.extend(classes.iter().map(|(id, plane)| {
            (
                plane.class.id.clone(),
                TypeLocation {
                    file_id: (*id).into(),
                    line: plane.line,
                    field_lines: plane.field_lines.clone(),
                    constructor_line: plane.constructor_line,
                },
            )
        }));
    }
    for (class, (id, plane)) in project.files.iter_mut().zip(classes) {
        validate_declarations(
            class,
            id,
            &plane.expressions,
            &known_types,
            &mut diagnostics,
        );
        for pending in &plane.methods {
            attach_method(class, id, pending, &known_types, &mut diagnostics);
        }
    }
    for (file, static_class) in parsed.iter().zip(static_classes) {
        for pending in &file.functions {
            let index = if let Some(receiver) = &pending.receiver {
                match external_target(&project, &file.package, receiver) {
                    Ok(index) => index,
                    Err(message) => {
                        diagnostics.push(error(
                            file.id,
                            format!("m:{}", pending.name),
                            pending.signature_line,
                            message,
                        ));
                        continue;
                    }
                }
            } else {
                static_class.expect("standalone functions have a static class")
            };
            let class = &mut project.files[index];
            merge_imports(class, &file.imports);
            attach_method(class, file.id, pending, &known_types, &mut diagnostics);
        }
    }
    let entry = project
        .files
        .iter()
        .position(|class| {
            class.kind == PlaneKind::Class
                && class
                    .methods
                    .iter()
                    .any(|method| method.is_static && method.name == "main")
        })
        .or_else(|| {
            project.files.iter().position(|class| {
                class.kind == PlaneKind::Class
                    && class.methods.iter().any(|method| method.name == "main")
            })
        })
        .or_else(|| {
            project
                .files
                .iter()
                .position(|class| class.kind == PlaneKind::Class && class.class_name == "Main")
        })
        .or_else(|| {
            project
                .files
                .iter()
                .position(|class| class.kind == PlaneKind::Class)
        });
    if let Some(index) = entry {
        let class = &mut project.files[index];
        class.is_entry = true;
        project.entry_class.clone_from(&class.class_name);
    }
    LoadedProject {
        project,
        diagnostics,
    }
}

fn discover_sources(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with('.')
                && !matches!(name.as_ref(), "target" | "node_modules" | "dist")
            {
                discover_sources(&path, paths)?;
            }
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "magie") {
            paths.push(path);
        }
    }
    Ok(())
}

/// Loads one source file, or all source files below a directory in relative path order.
pub fn load_project_from_path(path: &Path) -> Result<LoadedProject, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut paths = Vec::new();
    let (root, name) = if metadata.is_dir() {
        discover_sources(path, &mut paths)?;
        (path, path.file_name())
    } else if metadata.is_file() && path.extension().is_some_and(|ext| ext == "magie") {
        paths.push(path.to_path_buf());
        (
            path.parent().unwrap_or_else(|| Path::new("")),
            path.file_stem(),
        )
    } else {
        return Err(format!(
            "{} is not a .magie file or directory",
            path.display()
        ));
    };
    if paths.is_empty() {
        return Err(format!("{} contains no .magie files", path.display()));
    }

    let mut files = paths
        .into_iter()
        .map(|path| {
            let id = path
                .strip_prefix(root)
                .expect("discovered path is below the source root")
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            (id, path)
        })
        .collect::<Vec<_>>();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let files = files
        .into_iter()
        .map(|(id, path)| {
            fs::read_to_string(&path)
                .map(|source| (id, source))
                .map_err(|e| format!("{}: {e}", path.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let name = name.and_then(|name| name.to_str()).unwrap_or("magie");
    Ok(load_project_from_sources(name, &files))
}

fn default_suffix(expr: Option<&str>) -> String {
    expr.map_or_else(String::new, |expr| format!(" = {expr}"))
}

fn write_indented(out: &mut String, source: &str) {
    for line in source.lines() {
        if line.trim().is_empty() {
            out.push('\n');
        } else {
            writeln!(out, "    {line}").unwrap();
        }
    }
}

fn quote_string(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

/// Formats one plane, including any methods merged into it from other files.
pub fn format_magie_file(cf: &ClassFile) -> String {
    let mut out = format!(
        "package {}\n\n",
        if cf.package.is_empty() {
            "app"
        } else {
            &cf.package
        }
    );
    for imp in &cf.imports {
        writeln!(out, "import {}", imp.target).unwrap();
    }
    if !cf.imports.is_empty() {
        out.push('\n');
    }
    let kind = match cf.kind {
        PlaneKind::Class => "class",
        PlaneKind::Interface => "interface",
        PlaneKind::Enum => "enum",
    };
    write!(out, "{kind} {}", cf.class_name).unwrap();
    if let Some(parent) = &cf.extends {
        write!(out, " extends {parent}").unwrap();
    }
    if !cf.implements.is_empty() {
        write!(out, " implements {}", cf.implements.join(", ")).unwrap();
    }
    out.push_str(" {\n");

    for invariant in &cf.invariants {
        write!(out, "    invariant {}", invariant.expr).unwrap();
        if invariant.message != invariant.expr {
            write!(out, " : {}", quote_string(&invariant.message)).unwrap();
        }
        out.push('\n');
    }
    for field in &cf.fields {
        let visibility = match field.visibility {
            Visibility::Public => "public",
            Visibility::Private => "private",
        };
        writeln!(
            out,
            "    {visibility} {} {}{}",
            field.ty,
            field.name,
            default_suffix(field.default_expr.as_deref())
        )
        .unwrap();
    }
    for def in &cf.structs {
        writeln!(out, "    struct {} {{", def.name).unwrap();
        for member in &def.members {
            writeln!(
                out,
                "        {} {}{}",
                member.ty,
                member.name,
                default_suffix(member.default_expr.as_deref())
            )
            .unwrap();
        }
        out.push_str("    }\n");
    }
    if let Some(ctor) = &cf.constructor {
        let params = ctor
            .params
            .iter()
            .map(|p| format!("{} {}", p.ty, p.name))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "    new {}({params}) {{", cf.class_name).unwrap();
        write_indented(&mut out, &format_body(&ctor.body));
        out.push_str("    }\n");
    }
    for variant in &cf.enum_variants {
        writeln!(out, "    {variant},").unwrap();
    }
    let methods = format_methods_buffer(cf);
    if !methods.trim().is_empty() {
        if !out.ends_with(" {\n") {
            out.push('\n');
        }
        write_indented(&mut out, methods.trim_matches('\n'));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check_project;

    fn load(files: &[(&str, &str)]) -> LoadedProject {
        let files = files
            .iter()
            .map(|&(id, text)| (id.into(), text.into()))
            .collect::<Vec<_>>();
        load_project_from_sources("school", &files)
    }

    #[test]
    fn merged_project_runs_in_the_interpreter_and_as_c99() {
        let loaded = load(&[
            (
                "Actions.magie",
                r#"package school
import <stdint.h>
import People
public func (Student s) hoge() int => s.secret() + s.grade
public func (Teacher t) hoge() string {
    People p
    return $"teacher {t.name}"
}
"#,
            ),
            (
                "Main.magie",
                r#"package school
public func main() int {
    Student student = new Student(7)
    Teacher teacher = new Teacher("Ada")
    println(student.hoge())
    println(teacher.hoge())
    return 0
}
"#,
            ),
            (
                "Teacher.magie",
                r#"package school
class Teacher extends People {
    new Teacher(string name) { this.name = name }
}
"#,
            ),
            (
                "Student.magie",
                r#"package school
import <stdint.h>
class Student extends People {
    int grade
    new Student(int grade) { this.grade = grade }
    private func (Student s) secret() int => s.grade * 2
}
"#,
            ),
            (
                "People.magie",
                "package school\nclass People { public string name }",
            ),
        ]);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert!(
            check_project(&loaded.project).is_empty(),
            "{:?}",
            check_project(&loaded.project)
        );
        assert_eq!(loaded.project.entry_class, "Main");
        let student = loaded
            .project
            .files
            .iter()
            .find(|file| file.class_name == "Student")
            .unwrap();
        assert_eq!(student.methods[1].id, "m:hoge");
        assert_eq!(student.methods[1].source_start_line, 4);
        assert_eq!(student.methods[1].line_map, [4]);
        assert_eq!(
            student.methods[1].origin_file.as_deref(),
            Some("Actions.magie")
        );
        assert_eq!(student.imports.len(), 2);
        assert!(student.imports[0].is_stdlib);
        assert!(crate::c_gen::generate_project_c(&loaded.project).contains("#include <stdint.h>"));
        let (output, _) = crate::tests::assert_native_parity(&loaded.project, "merged_source");
        assert_eq!(output, "21\nteacher Ada\n");
    }

    #[test]
    fn rejects_invalid_external_targets_and_duplicate_declarations() {
        let loaded = load(&[
            ("Cross.magie", "package other\nfunc (Student s) hack() {}\nfunc (Missing m) test() {}"),
            ("Local.magie", "package school\nclass Student { func (Student s) run() {} }\ninterface Reader {}\nenum Dir { N, S }"),
            ("Actions.magie", "package school\nfunc (Reader r) read() {}\nfunc (Dir d) turn() {}\nfunc (Student s) run() {}"),
            ("Duplicate.magie", "package school\nclass Student {}"),
        ]);
        assert_eq!(loaded.diagnostics.len(), 6, "{:?}", loaded.diagnostics);
        let find = |id: &str, line| {
            loaded
                .diagnostics
                .iter()
                .find(|e| e.file_id == id && e.line == Some(line))
                .unwrap()
        };
        assert_eq!(find("Cross.magie", 2).message, "別パッケージ `school` のクラス `Student` には外部メソッドを追加できません（同一パッケージ内のみ許可）");
        assert_eq!(
            find("Cross.magie", 3).message,
            "外部メソッドの対象クラス `Missing` が見つかりません"
        );
        assert!(find("Actions.magie", 2).message.contains("Reader"));
        assert!(find("Actions.magie", 3).message.contains("Dir"));
        assert!(find("Actions.magie", 4).message.contains("重複"));
        assert!(find("Duplicate.magie", 2)
            .message
            .contains("school.Student"));
        assert_eq!(loaded.project.files[0].methods.len(), 1);
    }

    #[test]
    fn preserves_parse_errors_and_lines_from_external_bodies() {
        let loaded = load(&[
            ("Student.magie", "class Student {}"),
            ("Actions.magie", "package app\n\n@trace\nfunc (Student s) broken() int {\n    return 1 +\n}\nfunc (Student s) valid() int => 2"),
        ]);
        let methods = &loaded.project.files[0].methods;
        assert_eq!(methods.len(), 2);
        assert_eq!(methods[0].source_start_line, 4);
        assert_eq!(methods[0].line_map, [5]);
        assert_eq!(methods[0].parse_errors[0].line, 5);
        assert_eq!(methods[1].source_start_line, 7);
        for diagnostics in [loaded.diagnostics, check_project(&loaded.project)] {
            assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
            assert_eq!(diagnostics[0].file_id, "Actions.magie");
            assert_eq!(diagnostics[0].line, Some(5));
            assert_eq!(diagnostics[0].zone_id, "m:broken:L1");
        }
    }

    #[test]
    fn class_interface_and_enum_round_trip() {
        let loaded = load(&[(
            "app.magie",
            r#"/* comment with a } */ package academy.magic
import <stdio.h>
import People
class People {}
interface Speaker { public func speak() string }
enum Direction { North,
    South, /* before the close */ }
class Student /* comment
    inside the header */ extends People implements Speaker {
    invariant grade > 0 : "Grade is \"positive\"\n"
    invariant grade < 10
    public List<People> roster = new List<People>()
    Queue<Direction> directions; Stack<int> numbers
    int grade = 1
    struct Profile { string title = "/*text*/"; int level = 1 }
    public Profile profile
    new Student(int rank) {
        if rank > 0 {
            this.grade = rank
        }
    }
    @override
    public func (Student s) speak() string =>
        $"< {s.profile.title} >"
}
class Main {}
func main() int => 0
"#,
        )]);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert!(
            check_project(&loaded.project).is_empty(),
            "{:?}",
            check_project(&loaded.project)
        );
        assert_eq!(loaded.project.files.len(), 5);
        let student = &loaded.project.files[3];
        assert_eq!(student.fields[0].ty, "List<People>");
        assert_eq!(student.fields[1].visibility, Visibility::Private);
        assert_eq!(student.invariants[0].message, "Grade is \"positive\"\n");
        assert_eq!(student.invariants[1].message, "grade < 10");
        assert_eq!(
            student.structs[0].members[0].default_expr.as_deref(),
            Some("\"/*text*/\"")
        );
        assert_eq!(loaded.project.files[4].methods[0].name, "main");
        let files = loaded
            .project
            .files
            .iter()
            .map(|cf| (format!("{}.magie", cf.class_name), format_magie_file(cf)))
            .collect::<Vec<_>>();
        let round_trip = load_project_from_sources("academy", &files);
        assert!(
            round_trip.diagnostics.is_empty(),
            "{:?}",
            round_trip.diagnostics
        );
        assert!(check_project(&round_trip.project).is_empty());
        for (expected, actual) in loaded.project.files.iter().zip(&round_trip.project.files) {
            assert_eq!(actual.kind, expected.kind);
            assert_eq!(actual.fields, expected.fields);
            assert_eq!(actual.structs, expected.structs);
            assert_eq!(actual.invariants, expected.invariants);
            assert_eq!(actual.enum_variants, expected.enum_variants);
            assert_eq!(format_magie_file(actual), format_magie_file(expected));
        }
    }

    #[test]
    fn loads_one_file_or_a_sorted_directory_tree() {
        let dir = std::env::temp_dir().join(format!("magie_sources_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for sub in ["nested", ".git", "node_modules", "target", "dist"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
            fs::write(dir.join(sub).join("Z.magie"), "class Z {}").unwrap();
        }
        fs::write(dir.join("A.magie"), "class A {}\nfunc main() int => 0").unwrap();
        fs::write(dir.join("nested/ignored.txt"), "invalid syntax").unwrap();
        let loaded = load_project_from_path(&dir).unwrap();
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let ids: Vec<_> = loaded
            .project
            .files
            .iter()
            .map(|cf| cf.id.as_str())
            .collect();
        assert_eq!(ids, ["A.magie", "nested/Z.magie", "A.magie#Main"]);
        assert_eq!(loaded.project.entry_class, "Main");
        let single = load_project_from_path(&dir.join("nested/Z.magie")).unwrap();
        assert_eq!(single.project.files.len(), 1);
        assert_eq!(single.project.entry_class, "Z");
        assert_eq!(single.project.files[0].package, "app");
        fs::create_dir_all(dir.join("empty")).unwrap();
        assert!(load_project_from_path(&dir.join("empty")).is_err());
        assert!(load_project_from_path(&dir.join("missing")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
