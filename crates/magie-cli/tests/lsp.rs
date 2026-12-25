use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("magie lsp {} {name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn uri(path: &Path) -> String {
    let path = path
        .to_str()
        .unwrap()
        .replace('\\', "/")
        .replace(' ', "%20");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

struct Client {
    child: Child,
    input: ChildStdin,
    messages: Receiver<Value>,
    notifications: Vec<Value>,
    next_id: u32,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_magie"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (send, messages) = mpsc::channel();
        std::thread::spawn(move || loop {
            let mut header = String::new();
            if output.read_line(&mut header).unwrap() == 0 {
                break;
            }
            let length = header
                .strip_prefix("Content-Length: ")
                .unwrap()
                .trim()
                .parse::<usize>()
                .unwrap();
            header.clear();
            output.read_line(&mut header).unwrap();
            assert_eq!(header, "\r\n");
            let mut body = vec![0; length];
            output.read_exact(&mut body).unwrap();
            send.send(serde_json::from_slice(&body).unwrap()).unwrap();
        });
        Self {
            child,
            input,
            messages,
            notifications: Vec::new(),
            next_id: 0,
        }
    }

    fn send(&mut self, message: Value) {
        let body = serde_json::to_vec(&message).unwrap();
        // Exercise both line endings, a secondary header, and UTF-8 byte lengths.
        let newline = if self.next_id.is_multiple_of(2) {
            "\r\n"
        } else {
            "\n"
        };
        write!(
            self.input,
            "Content-Type: application/vscode-jsonrpc; charset=utf-8{newline}Content-Length: {}{newline}{newline}",
            body.len()
        )
        .unwrap();
        self.input.write_all(&body).unwrap();
        self.input.flush().unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn response(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let message = self.messages.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(message["jsonrpc"], "2.0");
            if message["id"] == id {
                return message;
            }
            assert_eq!(message["method"], "textDocument/publishDiagnostics");
            self.notifications.push(message["params"].clone());
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let response = self.response(method, params);
        assert!(response.get("result").is_some(), "{method}: {response}");
        response["result"].clone()
    }

    fn diagnostics(&mut self) -> Vec<Value> {
        let response = self.response("test/unknown", Value::Null);
        assert_eq!(response["error"]["code"], -32601);
        std::mem::take(&mut self.notifications)
    }

    fn open(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": { "uri": uri, "languageId": "magie", "version": 1, "text": text }
            }),
        );
    }

    fn change(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri, "version": 2 },
                "contentChanges": [{ "text": text }]
            }),
        );
    }

    fn at(&mut self, method: &str, uri: &str, text: &str, needle: &str, offset: usize) -> Value {
        let byte = text.find(needle).unwrap() + offset;
        let prefix = &text[..byte];
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count();
        let character = prefix.rsplit('\n').next().unwrap().encode_utf16().count();
        self.request(
            method,
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
        )
    }

    fn shutdown(&mut self) {
        assert_eq!(self.request("shutdown", Value::Null), Value::Null);
        self.notify("exit", Value::Null);
        assert_eq!(self.child.wait().unwrap().code(), Some(0));
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const PEOPLE: &str = "package school\n\nclass People {\n    public string name\n    public func (People p) introduce() string => p.name\n}\n";
const STUDENT: &str = "package school\n\nclass Student extends People {\n    private int grade\n    invariant grade >= 1\n    new Student(int grade) {\n        this.grade = grade\n    }\n    private func (Student s) secret() int => s.grade\n}\n";
const ACTIONS: &str = "package school\n\n@trace\npublic func (Student s) updateGrade(int nextGrade) err {\n    s.grade = nextGrade\n    return nil\n}\n";
const MAIN: &str = "package school\n\npublic func main() int {\n    var tarou = new Student(2)\n    println(\"太郎 🪄\"); tarou.updateGrade(3)\n    println(tarou.introduce())\n    return 0\n}\n";

fn labels(items: &Value) -> Vec<&str> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect()
}

fn latest_diagnostics<'a>(messages: &'a [Value], uri: &str) -> &'a Value {
    &messages
        .iter()
        .rev()
        .find(|message| message["uri"] == uri)
        .unwrap()["diagnostics"]
}

#[test]
fn workspace_diagnostics_symbols_and_live_preview() {
    let temp = TestDir::new("workspace");
    let root = &temp.0;
    fs::create_dir(root.join("school")).unwrap();
    for (name, source) in [
        ("People.magie", PEOPLE),
        ("Student.magie", STUDENT),
        ("school/StudentActions.magie", ACTIONS),
        ("Main.magie", MAIN),
    ] {
        fs::write(root.join(name), source).unwrap();
    }
    for name in [".git", ".hidden", "target", "node_modules", "dist"] {
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("Broken.magie"), "broken").unwrap();
    }

    let mut client = Client::start();
    let capabilities = client.request("initialize", json!({ "rootUri": uri(root) }));
    assert_eq!(
        capabilities,
        json!({
            "capabilities": {
                "textDocumentSync": 1,
                "hoverProvider": true,
                "definitionProvider": true,
                "completionProvider": { "triggerCharacters": [".", "@"] }
            },
            "serverInfo": { "name": "magie-lsp", "version": "0.3.0" }
        })
    );
    client.notify("initialized", json!({}));
    client.notify("test/ignored", Value::Null);

    let people = uri(&root.join("People.magie"));
    let student = uri(&root.join("Student.magie"));
    let actions = uri(&root.join("school/StudentActions.magie"));
    let main = uri(&root.join("Main.magie"));
    for (doc, source) in [
        (&people, PEOPLE),
        (&student, STUDENT),
        (&actions, ACTIONS),
        (&main, MAIN),
    ] {
        client.open(doc, source);
    }
    let messages = client.diagnostics();
    for doc in [&people, &student, &actions, &main] {
        assert_eq!(latest_diagnostics(&messages, doc), &json!([]));
    }

    let broken = MAIN.replace("return 0", "return tarou.grade");
    client.change(&main, &broken);
    let messages = client.diagnostics();
    let errors = latest_diagnostics(&messages, &main);
    assert_eq!(errors.as_array().unwrap().len(), 1);
    assert_eq!(errors[0]["severity"], 1);
    assert_eq!(
        errors[0]["range"],
        json!({
            "start": { "line": 6, "character": 4 }, "end": { "line": 6, "character": 22 }
        })
    );
    assert!(errors[0]["message"]
        .as_str()
        .unwrap()
        .contains("Student.grade"));
    let preview = client.request("magie/renderSvg", json!({ "uri": main, "mode": "deploy" }));
    assert_eq!(preview["errorCount"], 1);

    client.change(&main, MAIN);
    assert_eq!(latest_diagnostics(&client.diagnostics(), &main), &json!([]));

    let annotations = client.at("textDocument/completion", &actions, ACTIONS, "@trace", 1);
    assert_eq!(
        labels(&annotations),
        ["@cache", "@override", "@bench", "@trace"]
    );
    assert!(annotations
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["kind"] == 14));

    let members = client.at(
        "textDocument/completion",
        &main,
        MAIN,
        "tarou.",
        "tarou.".len(),
    );
    assert!(labels(&members).contains(&"introduce"));
    assert!(labels(&members).contains(&"updateGrade"));
    assert!(labels(&members).contains(&"name"));
    assert!(!labels(&members).contains(&"secret"));
    assert!(!labels(&members).contains(&"grade"));

    let own_members = client.at("textDocument/completion", &actions, ACTIONS, "s.grade", 2);
    assert!(labels(&own_members).contains(&"grade"));
    assert!(labels(&own_members).contains(&"secret"));
    let annotation_hover = client.at("textDocument/hover", &actions, ACTIONS, "@trace", 0);
    assert!(annotation_hover["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("Log the arguments"));

    let hover = client.at("textDocument/hover", &main, MAIN, "Student(2)", 2);
    assert_eq!(hover["contents"]["kind"], "markdown");
    let summary = hover["contents"]["value"].as_str().unwrap();
    for text in [
        "class Student extends People",
        "invariant grade >= 1",
        "private int grade",
        "updateGrade",
    ] {
        assert!(summary.contains(text), "{summary}");
    }
    let hover = client.at("textDocument/hover", &main, MAIN, "updateGrade(3)", 2);
    assert!(hover["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("@trace\npublic func (Student s) updateGrade(int nextGrade) err"));

    for (doc, source, needle, offset, expected_uri, line) in [
        (&main, MAIN, "Student(2)", 2, &student, 2),
        (&main, MAIN, "updateGrade(3)", 2, &actions, 3),
        (&main, MAIN, "introduce()", 2, &people, 4),
        (&actions, ACTIONS, "s.grade", 4, &student, 3),
    ] {
        let definition = client.at("textDocument/definition", doc, source, needle, offset);
        assert_eq!(definition["uri"], *expected_uri);
        assert_eq!(definition["range"]["start"]["line"], line);
    }

    let class = client.request(
        "magie/renderSvg",
        json!({ "uri": actions, "mode": "class", "light": true }),
    );
    assert_eq!(class["title"], "Student (class)");
    assert_eq!(class["className"], "Student");
    assert_eq!(class["mode"], "class");
    assert_eq!(class["errorCount"], 0);
    let svg = class["svg"].as_str().unwrap();
    assert!(svg.starts_with("<?xml") && svg.contains("<svg") && svg.contains("#f7f6f2"));

    let live = format!(
        "\n{}",
        ACTIONS.replace("s.grade = nextGrade", "s.grade = nextGrade + 1")
    );
    client.change(&actions, &live);
    let definition = client.at("textDocument/definition", &main, MAIN, "updateGrade(3)", 2);
    assert_eq!(definition["uri"], actions);
    assert_eq!(definition["range"]["start"]["line"], 4);
    let edited = client.request("magie/renderSvg", json!({ "uri": actions, "light": true }));
    assert_eq!(edited["mode"], "class");
    assert_ne!(edited["svg"], class["svg"]);
    assert_eq!(
        fs::read_to_string(root.join("school/StudentActions.magie")).unwrap(),
        ACTIONS
    );
    let deploy = client.request(
        "magie/renderSvg",
        json!({ "uri": actions, "mode": "deploy" }),
    );
    assert_eq!(deploy["mode"], "deploy");
    assert_eq!(deploy["className"], Value::Null);
    assert_eq!(deploy["errorCount"], 0);
    assert!(deploy["svg"].as_str().unwrap().contains("<svg"));
    let default_deploy = client.request("magie/renderSvg", json!({ "uri": main }));
    assert_eq!(default_deploy["mode"], "deploy");
    client.shutdown();
}

#[test]
fn example_projects_isolate_diagnostics_and_deploy_previews() {
    let temp = TestDir::new("examples");
    let root = &temp.0;
    let source = "package app;\nclass Main {}\n";
    let sibling = "package app;\nclass Main {}\nclass SiblingOnly {}\n";
    for (name, text) in [
        ("examples/a/Main.magie", source),
        ("examples/b/Main.magie", sibling),
        ("web/dist/examples/a/Main.magie", source),
    ] {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fs::write(root.join("examples/manifest.json"), "{}").unwrap();

    let a = uri(&root.join("examples/a/Main.magie"));
    let b = uri(&root.join("examples/b/Main.magie"));
    let mut client = Client::start();
    client.request("initialize", json!({ "rootUri": uri(root) }));
    client.open(&a, source);
    assert_eq!(latest_diagnostics(&client.diagnostics(), &a), &json!([]));

    let deploy = json!({ "uri": a, "mode": "deploy" });
    let preview = client.request("magie/renderSvg", deploy.clone());
    assert_eq!(preview["title"], "a (deploy)");
    assert_eq!(preview["errorCount"], 0);
    let svg = preview["svg"].as_str().unwrap();
    assert!(svg.contains("<title>Main</title>"));
    assert!(!svg.contains("SiblingOnly"));

    client.open(&b, &format!("{sibling}broken\n"));
    assert_eq!(
        latest_diagnostics(&client.diagnostics(), &b)[0]["severity"],
        1
    );

    client.change(&a, source);
    let diagnostics = client.diagnostics();
    assert_eq!(latest_diagnostics(&diagnostics, &a), &json!([]));
    assert_eq!(latest_diagnostics(&diagnostics, &b), &json!([]));
    assert_eq!(client.request("magie/renderSvg", deploy), preview);
    client.shutdown();
}

#[test]
fn unsaved_sources_static_and_collection_completion_and_close() {
    let root = TestDir::new("open buffers");
    let outside = TestDir::new("standalone");
    let math = uri(&root.0.join("Math.magie"));
    let main = uri(&root.0.join("Main.magie"));
    let standalone = uri(&outside.0.join("Standalone.magie"));
    let math_text = "enum Direction { North, South }\n\nclass ArcaneMath {\n    public static func sum() int => 1\n    private static func secret() int => ArcaneMath.sum()\n}\n";
    let main_text = "public func main() int {\n    List<int> nums = [1]\n    var pile = new Stack<int>()\n    nums.len()\n    pile.peek()\n    Direction.North\n    return ArcaneMath.sum()\n}\n";
    let mut client = Client::start();
    client.request(
        "initialize",
        json!({ "workspaceFolders": [{ "uri": uri(&root.0) }] }),
    );
    client.open(&math, math_text);
    client.open(&main, main_text);

    let general = client.at("textDocument/completion", &main, main_text, "return", 0);
    for label in ["package", "List", "ArcaneMath", "Direction"] {
        assert!(labels(&general).contains(&label));
    }

    let enum_items = client.at(
        "textDocument/completion",
        &main,
        main_text,
        "Direction.North",
        10,
    );
    assert_eq!(labels(&enum_items), ["North", "South"]);
    assert_eq!(enum_items[0]["kind"], 20);

    let static_items = client.at(
        "textDocument/completion",
        &main,
        main_text,
        "ArcaneMath.sum()",
        11,
    );
    assert_eq!(labels(&static_items), ["sum"]);
    let own_items = client.at(
        "textDocument/completion",
        &math,
        math_text,
        "ArcaneMath.sum()",
        11,
    );
    assert_eq!(labels(&own_items), ["sum", "secret"]);

    let list_items = client.at("textDocument/completion", &main, main_text, "nums.len()", 5);
    assert_eq!(
        labels(&list_items),
        [
            "add(x)",
            "get(i)",
            "set(i, x)",
            "pop()",
            "len()",
            "isEmpty()",
            "reverse()",
            "contains(x)"
        ]
    );
    let stack_items = client.at(
        "textDocument/completion",
        &main,
        main_text,
        "pile.peek()",
        5,
    );
    assert_eq!(
        labels(&stack_items),
        ["push(x)", "pop()", "peek()", "len()", "isEmpty()"]
    );

    client.open(&standalone, "class Standalone {}\n");
    let preview = client.request(
        "magie/renderSvg",
        json!({ "uri": standalone, "mode": "class" }),
    );
    assert_eq!(preview["className"], "Standalone");
    assert_eq!(preview["errorCount"], 0);
    client.notify(
        "textDocument/didSave",
        json!({
            "textDocument": { "uri": standalone }, "text": "class Standalone {}\nbroken"
        }),
    );
    let diagnostics = client.diagnostics();
    assert_eq!(
        latest_diagnostics(&diagnostics, &standalone)[0]["severity"],
        1
    );
    client.notify(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": standalone } }),
    );
    assert_eq!(
        latest_diagnostics(&client.diagnostics(), &standalone),
        &json!([])
    );
    client.shutdown();
}

#[test]
fn rootless_session_uses_document_parent_and_requires_shutdown() {
    let root = TestDir::new("without root");
    let people = root.0.join("People.magie");
    fs::write(&people, PEOPLE).unwrap();
    let student = uri(&root.0.join("Student.magie"));
    let mut client = Client::start();
    client.request("initialize", json!({ "rootUri": null }));
    client.open(&student, STUDENT);
    let definition = client.at(
        "textDocument/definition",
        &student,
        STUDENT,
        "extends People",
        10,
    );
    assert_eq!(definition["uri"], uri(&people));
    assert_eq!(definition["range"]["start"]["line"], 2);
    client.notify("exit", Value::Null);
    assert_eq!(client.child.wait().unwrap().code(), Some(1));
}
