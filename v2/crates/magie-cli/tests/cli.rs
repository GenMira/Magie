use magie_core::source::load_project_from_path;
use magie_core::svg_render::{extract_svg_payload, SvgPayload};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("magie-cli-test-{}-{name}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn magie(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_magie"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) -> Output {
    assert!(
        output.status.success(),
        "{}\nstdout: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn read_svg(path: &Path) -> String {
    let svg = fs::read_to_string(path).unwrap();
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg "));
    assert!(svg.contains("<path d="));
    assert!(svg.ends_with("</svg>\n"));
    svg
}

#[test]
fn starter_checks_runs_builds_and_exports() {
    let temp = TestDir::new("starter");
    let cwd = &temp.0;
    success(magie(cwd, &["new", "school"]));
    for file in [
        "People.magie",
        "Student.magie",
        "StudentActions.magie",
        "Main.magie",
    ] {
        assert!(cwd.join("school").join(file).is_file());
    }
    assert_eq!(magie(cwd, &["new", "school"]).status.code(), Some(1));
    let check = success(magie(cwd, &["check", "school"]));
    assert_eq!(
        String::from_utf8(check.stdout).unwrap(),
        "✓ OK (3 types checked)\n"
    );

    let native = success(magie(cwd, &["run", "school"]));
    let interpreted = success(magie(cwd, &["run", "school", "--interp"]));
    assert_eq!(native.stdout, interpreted.stdout);
    assert_eq!(native.stdout, b"[0] Student: Tarou (Computer Science, grade 2)\n[1] Student: Miram (Magick Engineering, grade 4)\n");

    let binary = format!("school-program{}", std::env::consts::EXE_SUFFIX);
    success(magie(cwd, &["build", "school", "-o", &binary]));
    let built = success(Command::new(cwd.join(binary)).output().unwrap());
    assert_eq!(built.stdout, native.stdout);

    let c = success(magie(cwd, &["build", "school", "--emit-c", "-o", "-"]));
    assert!(String::from_utf8_lossy(&c.stdout).contains("int main(void)"));
    fs::write(cwd.join("generated.c"), &c.stdout).unwrap();
    success(
        Command::new("clang")
            .current_dir(cwd)
            .args(["-std=c99", "-fsyntax-only", "generated.c"])
            .output()
            .unwrap(),
    );
    success(magie(cwd, &["build", "school", "--emit-c"]));
    assert_eq!(fs::read(cwd.join("school.c")).unwrap(), c.stdout);

    let project = load_project_from_path(&cwd.join("school")).unwrap().project;
    let student = project
        .files
        .iter()
        .find(|file| file.class_name == "Student")
        .unwrap();
    success(magie(
        cwd,
        &["svg", "school", "--deploy", "-o", "deployment.svg"],
    ));
    let deployment = read_svg(&cwd.join("deployment.svg"));
    assert_eq!(deployment.matches(") scale(").count(), 3);
    assert_eq!(
        extract_svg_payload(&deployment).unwrap(),
        SvgPayload::Project {
            project: project.clone()
        }
    );
    success(magie(cwd, &["svg", "school"]));
    assert_eq!(read_svg(&cwd.join("school_deployment.svg")), deployment);
    success(magie(
        cwd,
        &["svg", "school", "--class", "Student", "--light"],
    ));
    let class = read_svg(&cwd.join("Student.svg"));
    assert_eq!(
        extract_svg_payload(&class).unwrap(),
        SvgPayload::Class {
            class_file: student.clone()
        }
    );
    assert!(class.contains("#f7f6f2"));
    assert!(class.contains("<title>Student</title>"));
    assert!(!class.contains(") scale("));
}

#[test]
fn check_reports_private_field_at_the_source_line() {
    let temp = TestDir::new("private");
    fs::write(temp.0.join("Private.magie"), "package school\nclass Student { private int grade }\npublic func main() int {\n    var s = new Student()\n    return s.grade\n}\n").unwrap();
    let output = magie(&temp.0, &["check", "Private.magie"]);
    assert_eq!(output.status.code(), Some(1));
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(
        diagnostic.contains("Private.magie:5: error: "),
        "{diagnostic}"
    );
    assert!(
        diagnostic.contains("private") && diagnostic.contains("Student.grade"),
        "{diagnostic}"
    );
}

#[test]
fn direct_execution_and_svg_with_syntax_errors() {
    let temp = TestDir::new("single");
    fs::write(temp.0.join("Main.magie"), "public func main() int => 7\n").unwrap();
    for args in [&["Main.magie"][..], &["Main.magie", "--interp"][..]] {
        assert_eq!(magie(&temp.0, args).status.code(), Some(7));
    }
    fs::write(
        temp.0.join("Main.magie"),
        "public func main() int {\n    return 1 +\n}\n",
    )
    .unwrap();
    success(magie(&temp.0, &["svg", "Main.magie"]));
    let svg = read_svg(&temp.0.join("Main.svg"));
    assert!(svg.contains("stroke=\"#e63956\""));
    let mut project = load_project_from_path(&temp.0.join("Main.magie"))
        .unwrap()
        .project;
    assert_eq!(
        extract_svg_payload(&svg).unwrap(),
        SvgPayload::Class {
            class_file: project.files.remove(0)
        }
    );

    fs::write(
        temp.0.join("glyphs.json"),
        r#"{"glyphs":{"rune.m":{"path":"M1 1L2 2"}}}"#,
    )
    .unwrap();
    success(magie(
        &temp.0,
        &["svg", "Main.magie", "--glyphs", "glyphs.json"],
    ));
    assert!(read_svg(&temp.0.join("Main.svg")).contains("<path d=\"M1 1L2 2\""));
}
