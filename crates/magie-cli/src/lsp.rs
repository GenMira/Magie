mod symbols;

use magie_core::check::{check_project, Diagnostic};
use magie_core::deploy::build_deployment_scene;
use magie_core::ir::{ClassFile, GrimoireProject};
use magie_core::layout::build_class_scene;
use magie_core::source::{load_project_from_sources_with_locations, TypeLocation};
use magie_core::svg_render::{render_class_scene_svg, render_deployment_scene_svg};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Component, Path, PathBuf};

pub fn run() -> io::Result<i32> {
    serve(io::stdin().lock(), io::stdout().lock())
}

fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<i32> {
    let mut server = Server::default();
    while let Some(body) = read_frame(&mut input)? {
        let message: Value = match serde_json::from_slice(&body) {
            Ok(message) => message,
            Err(_) => {
                write_error(
                    &mut output,
                    &Value::Null,
                    RpcError(-32700, "Parse error".into()),
                )?;
                continue;
            }
        };
        let id = message.get("id");
        let method = message.get("method").and_then(Value::as_str);
        if message["jsonrpc"] != "2.0"
            || method.is_none()
            || id.is_some_and(|id| !matches!(id, Value::String(_) | Value::Number(_) | Value::Null))
        {
            write_error(
                &mut output,
                &Value::Null,
                RpcError(-32600, "Invalid request".into()),
            )?;
            continue;
        }

        let method = method.unwrap();
        let params = &message["params"];
        if let Some(id) = id {
            match server.request(method, params) {
                Ok(result) => write_frame(
                    &mut output,
                    &json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                )?,
                Err(error) => write_error(&mut output, id, error)?,
            }
        } else if method == "exit" {
            return Ok(i32::from(!server.shutdown));
        } else if !server.shutdown {
            if let Some(path) = server.update_document(method, params) {
                server.publish_diagnostics(&path, &mut output)?;
            }
        }
    }
    Ok(i32::from(!server.shutdown))
}

fn read_frame(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut length = None;
    let mut header = String::new();
    loop {
        header.clear();
        if input.read_line(&mut header)? == 0 {
            return if length.is_none() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "incomplete LSP headers",
                ))
            };
        }
        let header = header.trim_end_matches(['\r', '\n']);
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("Content-Length") {
                length = value.trim().parse::<u64>().ok();
            }
        }
    }
    let length = length.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "missing or invalid Content-Length",
        )
    })?;
    let mut body = Vec::new();
    input.take(length).read_to_end(&mut body)?;
    if body.len() as u64 != length {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "incomplete LSP body",
        ));
    }
    Ok(Some(body))
}

fn write_frame(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(&body)?;
    output.flush()
}

fn write_error(output: &mut impl Write, id: &Value, error: RpcError) -> io::Result<()> {
    write_frame(
        output,
        &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": error.0, "message": error.1 } }),
    )
}

struct RpcError(i32, String);

fn deserialize<T: DeserializeOwned>(params: &Value) -> Result<T, RpcError> {
    T::deserialize(params).map_err(|error| RpcError(-32602, error.to_string()))
}

fn document_path(uri: &str) -> Result<PathBuf, RpcError> {
    path_from_uri(uri).ok_or_else(|| RpcError(-32602, "Expected an absolute file URI".into()))
}

#[derive(Deserialize)]
struct Document {
    uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentParams {
    text_document: Document,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenParams {
    text_document: OpenDocument,
}

#[derive(Deserialize)]
struct OpenDocument {
    uri: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeParams {
    text_document: Document,
    content_changes: Vec<ContentChange>,
}

#[derive(Deserialize)]
struct ContentChange {
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveParams {
    text_document: Document,
    text: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PositionParams {
    text_document: Document,
    position: Position,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Position {
    line: usize,
    character: usize,
}

#[derive(Serialize)]
struct Range {
    start: Position,
    end: Position,
}

impl Range {
    fn on_line(line: usize, start: usize, end: usize) -> Self {
        Self {
            start: Position {
                line,
                character: start,
            },
            end: Position {
                line,
                character: end,
            },
        }
    }
}

fn line_text(source: &str, line: usize) -> Option<&str> {
    source
        .split('\n')
        .nth(line)
        .map(|text| text.trim_end_matches('\r'))
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_offset(text: &str, character: usize) -> usize {
    let mut units = 0;
    for (offset, ch) in text.char_indices() {
        units += ch.len_utf16();
        if units > character {
            return offset;
        }
    }
    text.len()
}

fn source_range(source: &str, line: usize) -> Range {
    let text = line_text(source, line).unwrap_or_default();
    let start = utf16_len(text) - utf16_len(text.trim_start());
    Range::on_line(line, start, start.max(utf16_len(text.trim_end())))
}

#[derive(Default)]
struct Server {
    root_dir: Option<PathBuf>,
    open_docs: HashMap<PathBuf, String>,
    open_uris: HashMap<PathBuf, String>,
    published: BTreeMap<PathBuf, String>,
    shutdown: bool,
}

impl Server {
    fn request(&mut self, method: &str, params: &Value) -> Result<Value, RpcError> {
        if self.shutdown {
            return Err(RpcError(-32600, "Server has shut down".into()));
        }
        match method {
            "initialize" => {
                self.root_dir = params["rootUri"]
                    .as_str()
                    .and_then(path_from_uri)
                    .or_else(|| {
                        params["workspaceFolders"][0]["uri"]
                            .as_str()
                            .and_then(path_from_uri)
                    });
                Ok(json!({
                    "capabilities": {
                        "textDocumentSync": 1,
                        "hoverProvider": true,
                        "definitionProvider": true,
                        "completionProvider": { "triggerCharacters": [".", "@"] }
                    },
                    "serverInfo": { "name": "magie-lsp", "version": env!("CARGO_PKG_VERSION") }
                }))
            }
            "shutdown" => {
                self.shutdown = true;
                Ok(Value::Null)
            }
            "textDocument/completion" | "textDocument/hover" | "textDocument/definition" => {
                let params: PositionParams = deserialize(params)?;
                let path = document_path(&params.text_document.uri)?;
                let workspace = self.analyze(&path);
                Ok(symbols::query(
                    self,
                    &workspace,
                    &path,
                    params.position,
                    method,
                ))
            }
            "magie/renderSvg" => {
                let params: RenderParams = deserialize(params)?;
                let path = document_path(&params.uri)?;
                self.analyze(&path).render(&path, params)
            }
            _ => Err(RpcError(-32601, "Method not found".into())),
        }
    }

    fn update_document(&mut self, method: &str, params: &Value) -> Option<PathBuf> {
        match method {
            "textDocument/didOpen" => {
                let doc = deserialize::<OpenParams>(params).ok()?.text_document;
                let path = path_from_uri(&doc.uri)?;
                if !is_magie(&path) {
                    return None;
                }
                self.open_docs.insert(path.clone(), doc.text);
                self.open_uris.insert(path.clone(), doc.uri);
                Some(path)
            }
            "textDocument/didChange" => {
                let params: ChangeParams = deserialize(params).ok()?;
                let path = path_from_uri(&params.text_document.uri)?;
                let change = params.content_changes.into_iter().last()?;
                *self.open_docs.get_mut(&path)? = change.text;
                Some(path)
            }
            "textDocument/didSave" => {
                let params: SaveParams = deserialize(params).ok()?;
                let path = path_from_uri(&params.text_document.uri)?;
                if let Some(text) = params.text {
                    *self.open_docs.get_mut(&path)? = text;
                }
                // A save without text leaves the latest full buffer authoritative.
                is_magie(&path).then_some(path)
            }
            "textDocument/didClose" => {
                let uri = deserialize::<DocumentParams>(params)
                    .ok()?
                    .text_document
                    .uri;
                let path = path_from_uri(&uri)?;
                self.open_docs.remove(&path)?;
                self.open_uris.remove(&path);
                Some(path)
            }
            _ => None,
        }
    }

    fn uri(&self, path: &Path) -> String {
        self.open_uris
            .get(path)
            .or_else(|| self.published.get(path))
            .cloned()
            .unwrap_or_else(|| file_uri(path))
    }

    fn analyze(&self, target: &Path) -> Workspace {
        let root = resolve_project_root(self.root_dir.as_deref(), target);
        let mut paths = Vec::new();
        discover_sources(root, &mut paths);
        if is_magie(target) {
            paths.push(target.to_owned());
        }

        let mut files: HashMap<_, _> = self
            .open_docs
            .iter()
            .filter(|(path, _)| path.as_path() == target || path.starts_with(root))
            .map(|(path, text)| (path.clone(), text.clone()))
            .collect();
        for path in paths {
            if let std::collections::hash_map::Entry::Vacant(entry) = files.entry(path) {
                if let Ok(text) = fs::read_to_string(entry.key()) {
                    entry.insert(text);
                }
            }
        }
        let mut files: Vec<_> = files
            .into_iter()
            .map(|(path, text)| (relative_id(root, &path), path, text))
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut paths_by_id = HashMap::new();
        let mut source_indices = HashMap::new();
        let mut sources = Vec::with_capacity(files.len());
        for (id, path, text) in files {
            source_indices.insert(path.clone(), sources.len());
            paths_by_id.insert(id.clone(), path);
            sources.push((id, text));
        }
        let name = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("magie");
        let (loaded, type_locations) = load_project_from_sources_with_locations(name, &sources);
        let diagnostics = loaded
            .diagnostics
            .into_iter()
            .chain(check_project(&loaded.project));
        let mut workspace = Workspace {
            project: loaded.project,
            sources,
            paths_by_id,
            source_indices,
            type_locations,
            diagnostics: BTreeMap::new(),
            error_count: 0,
        };
        workspace.group_diagnostics(diagnostics);
        workspace
    }

    fn publish_diagnostics(&mut self, target: &Path, output: &mut impl Write) -> io::Result<()> {
        let mut workspace = self.analyze(target);
        let mut uris = std::mem::take(&mut self.published);
        for path in workspace.diagnostics.keys() {
            uris.entry(path.clone()).or_insert_with(|| self.uri(path));
        }
        uris.extend(
            self.open_uris
                .iter()
                .map(|(path, uri)| (path.clone(), uri.clone())),
        );
        for (path, uri) in uris {
            let diagnostics = workspace.diagnostics.remove(&path).unwrap_or_default();
            if !diagnostics.is_empty() {
                self.published.insert(path, uri.clone());
            }
            write_frame(
                output,
                &json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": { "uri": uri, "diagnostics": diagnostics }
                }),
            )?;
        }
        Ok(())
    }
}

struct Workspace {
    project: GrimoireProject,
    sources: Vec<(String, String)>,
    paths_by_id: HashMap<String, PathBuf>,
    source_indices: HashMap<PathBuf, usize>,
    type_locations: HashMap<String, TypeLocation>,
    diagnostics: BTreeMap<PathBuf, Vec<Value>>,
    error_count: usize,
}

impl Workspace {
    fn source(&self, path: &Path) -> Option<(&str, &str)> {
        let (id, text) = &self.sources[*self.source_indices.get(path)?];
        Some((id, text))
    }

    fn path(&self, id: &str) -> Option<&Path> {
        self.paths_by_id
            .get(id)
            .or_else(|| {
                self.type_locations
                    .get(id)
                    .and_then(|loc| self.paths_by_id.get(&loc.file_id))
            })
            .or_else(|| {
                id.rsplit_once('#')
                    .and_then(|(file, _)| self.paths_by_id.get(file))
            })
            .map(PathBuf::as_path)
    }

    fn group_diagnostics(&mut self, diagnostics: impl Iterator<Item = Diagnostic>) {
        let mut seen = HashSet::new();
        for diagnostic in diagnostics {
            let Some(path) = self.path(&diagnostic.file_id) else {
                continue;
            };
            let line = diagnostic
                .line
                .or_else(|| {
                    self.type_locations
                        .get(&diagnostic.file_id)
                        .map(|loc| loc.line)
                })
                .unwrap_or(1)
                .saturating_sub(1);
            let severity = if diagnostic.severity == "warning" {
                2
            } else {
                1
            };
            if !seen.insert((path.to_owned(), line, severity, diagnostic.message.clone())) {
                continue;
            }
            let source = self.source(path).map_or("", |(_, text)| text);
            let entry = json!({
                "range": source_range(source, line),
                "severity": severity,
                "source": "magie",
                "message": diagnostic.message
            });
            self.diagnostics
                .entry(path.to_owned())
                .or_default()
                .push(entry);
            self.error_count += usize::from(severity == 1);
        }
    }

    fn render(&self, path: &Path, params: RenderParams) -> Result<Value, RpcError> {
        let project = &self.project;
        let Some(first) = project.files.first() else {
            return Err(RpcError(-32000, "No types available to render".into()));
        };
        let matched = self.source(path).and_then(|(id, _)| self.preview_class(id));
        let deploy = match params.mode {
            Some(RenderMode::Deploy) => true,
            Some(RenderMode::Class) => false,
            None => matched.is_none() && project.files.len() > 1,
        };
        let (svg, title, class_name, mode) = if deploy {
            (
                render_deployment_scene_svg(&build_deployment_scene(project), params.light, None),
                format!("{} (deploy)", project.name),
                None,
                "deploy",
            )
        } else {
            let class = matched
                .or_else(|| project.files.iter().find(|class| class.is_entry))
                .unwrap_or(first);
            (
                render_class_scene_svg(&build_class_scene(project, &class.id), params.light, None),
                format!("{} (class)", class.class_name),
                Some(&class.class_name),
                "class",
            )
        };
        Ok(json!({
            "svg": svg.map_err(|error| RpcError(-32000, error))?,
            "title": title,
            "className": class_name,
            "mode": mode,
            "errorCount": self.error_count
        }))
    }

    fn preview_class(&self, file_id: &str) -> Option<&ClassFile> {
        self.project
            .files
            .iter()
            .find(|class| {
                self.type_locations
                    .get(&class.id)
                    .is_some_and(|loc| loc.file_id == file_id)
            })
            .or_else(|| {
                self.project.files.iter().find(|class| {
                    class.methods.iter().any(|method| {
                        !method.is_static && method.origin_file.as_deref() == Some(file_id)
                    })
                })
            })
    }
}

#[derive(Deserialize)]
struct RenderParams {
    uri: String,
    mode: Option<RenderMode>,
    #[serde(default)]
    light: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum RenderMode {
    Class,
    Deploy,
}

fn is_magie(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "magie")
}

fn resolve_project_root<'a>(workspace_root: Option<&'a Path>, target: &'a Path) -> &'a Path {
    for dir in target.ancestors().skip(1) {
        if workspace_root.is_some_and(|root| dir == root || !dir.starts_with(root)) {
            break;
        }
        if dir
            .parent()
            .is_some_and(|parent| parent.join("manifest.json").is_file())
        {
            return dir;
        }
    }
    workspace_root.or_else(|| target.parent()).unwrap_or(target)
}

fn discover_sources(root: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with('.')
                && !matches!(name.as_ref(), "target" | "node_modules" | "dist")
            {
                discover_sources(&path, paths);
            }
        } else if kind.is_file() && is_magie(&path) {
            paths.push(path);
        }
    }
}

fn relative_id(root: &Path, path: &Path) -> String {
    let mut root = root.components().peekable();
    let mut suffix = path.components().peekable();
    while root.peek().is_some() && root.peek() == suffix.peek() {
        root.next();
        suffix.next();
    }
    if root
        .peek()
        .is_some_and(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
    {
        return path.to_string_lossy().replace('\\', "/");
    }
    root.map(|_| "..".into())
        .chain(suffix.map(|part| part.as_os_str().to_string_lossy()))
        .collect::<Vec<_>>()
        .join("/")
}

fn path_from_uri(uri: &str) -> Option<PathBuf> {
    let uri = uri.strip_prefix("file://")?;
    let path = if uri.starts_with('/') {
        uri
    } else {
        let (host, path) = uri.split_at(uri.find('/')?);
        if !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        path
    };

    let mut decoded = Vec::new();
    let mut bytes = path.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            byte
        });
    }
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        PathBuf::from(std::ffi::OsString::from_vec(decoded))
    };
    #[cfg(not(unix))]
    let path = {
        let path = String::from_utf8(decoded).ok()?;
        let path = if cfg!(windows) && path.as_bytes().get(2) == Some(&b':') {
            &path[1..]
        } else {
            &path
        };
        PathBuf::from(path)
    };
    if !path.is_absolute() || path.as_os_str().as_encoded_bytes().contains(&0) {
        return None;
    }
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(part),
        }
    }
    Some(normalized)
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    #[cfg(windows)]
    let path = {
        uri.push('/');
        path.to_string_lossy().replace('\\', "/")
    };
    #[cfg(windows)]
    let bytes = path.as_bytes();
    #[cfg(not(windows))]
    let bytes = path.as_os_str().as_encoded_bytes();
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            uri.push(byte as char);
        } else {
            use std::fmt::Write;
            write!(uri, "%{byte:02X}").unwrap();
        }
    }
    uri
}
