mod lsp;

use magie_core::c_gen::generate_project_c;
use magie_core::check::{check_project, Diagnostic};
use magie_core::deploy::build_deployment_scene;
use magie_core::interp::interpret_project;
use magie_core::ir::GrimoireProject;
use magie_core::layout::build_class_scene;
use magie_core::source::{load_project_from_path, LoadedProject};
use magie_core::svg_render::{
    render_class_scene_svg_with_payload, render_deployment_scene_svg_with_payload,
};
use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command, ExitStatus};

const HELP: &str = "Usage:
  magie run <path> [--interp]
  magie <file.magie> [--interp]
  magie build <path> [-o <output>] [--emit-c]
  magie check <path>
  magie svg <path> [--class <ClassName> | --deploy] [-o <out.svg>] [--light] [--glyphs <pack.json>]
  magie new <dir>
  magie lsp
  magie --help | -h
  magie --version | -V

A project path can be a .magie file or a directory of .magie files.
Run and build use Clang or GCC by default. Use --emit-c -o - to write C99 to stdout.";

#[derive(Default)]
struct Options {
    output: Option<PathBuf>,
    class: Option<String>,
    glyphs: Option<PathBuf>,
    interp: bool,
    emit_c: bool,
    deploy: bool,
    light: bool,
}

fn parse_options(command: &str, args: &[OsString]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = |args: &mut std::slice::Iter<'_, OsString>| {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{} requires a value", arg.to_string_lossy()))
        };
        match (command, arg.to_str()) {
            ("run", Some("--interp")) => options.interp = true,
            ("build", Some("--emit-c")) => options.emit_c = true,
            ("build" | "svg", Some("-o")) => options.output = Some(value(&mut args)?.into()),
            ("svg", Some("--class")) => {
                options.class = Some(
                    value(&mut args)?
                        .into_string()
                        .map_err(|_| "--class requires a UTF-8 class name")?,
                );
            }
            ("svg", Some("--glyphs")) => options.glyphs = Some(value(&mut args)?.into()),
            ("svg", Some("--deploy")) => options.deploy = true,
            ("svg", Some("--light")) => options.light = true,
            _ => {
                return Err(format!(
                    "unexpected argument for {command}: {}",
                    arg.to_string_lossy()
                ))
            }
        }
    }
    if options.deploy && options.class.is_some() {
        return Err("--class and --deploy are mutually exclusive".into());
    }
    Ok(options)
}

fn print_diagnostics(diagnostics: &[Diagnostic]) {
    let mut seen = HashSet::new();
    for d in diagnostics {
        if !seen.insert((&d.file_id, d.line, &d.severity, &d.message)) {
            continue;
        }
        match d.line {
            Some(line) => eprintln!("{}:{line}: {}: {}", d.file_id, d.severity, d.message),
            None => eprintln!("{}: {}: {}", d.file_id, d.severity, d.message),
        }
    }
}

fn write_file(path: &Path, contents: &str) -> Result<(), String> {
    fs::write(path, contents).map_err(|err| format!("{}: {err}", path.display()))
}

fn write_stdout(contents: &str) -> Result<(), String> {
    io::stdout()
        .lock()
        .write_all(contents.as_bytes())
        .map_err(|err| format!("stdout: {err}"))
}

struct TempDir(PathBuf);

impl TempDir {
    fn create() -> Result<Self, String> {
        let root = env::temp_dir();
        for index in 0..128 {
            let path = root.join(format!("magie-{}-{index}", process::id()));
            let mut dir = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                dir.mode(0o700);
            }
            match dir.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(format!("{}: {err}", path.display())),
            }
        }
        Err(format!(
            "could not create a temporary directory in {}",
            root.display()
        ))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn compile(project: &GrimoireProject, temp: &TempDir, output: &Path) -> Result<(), String> {
    let source = temp.0.join("project.c");
    write_file(&source, &generate_project_c(project))?;
    for compiler in ["clang", "gcc"] {
        let mut command = Command::new(compiler);
        command
            .args(["-std=c99", "-O2"])
            .arg(&source)
            .arg("-o")
            .arg(output);
        #[cfg(unix)]
        command.arg("-lm");
        match command.status() {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => return Err(format!("{compiler} failed ({status})")),
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(format!("could not start {compiler}: {err}")),
        }
    }
    Err("could not find clang or gcc on PATH".into())
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

fn run(project: &GrimoireProject, interp: bool) -> Result<i32, String> {
    if interp {
        let result = interpret_project(project, 200_000);
        write_stdout(&result.stdout)?;
        if let Some(error) = result.invariant_violation.or(result.error) {
            eprintln!("{error}");
            return Ok(1);
        }
        return Ok(result.exit_code);
    }
    let temp = TempDir::create()?;
    let binary = temp.0.join(format!("program{}", env::consts::EXE_SUFFIX));
    compile(project, &temp, &binary)?;
    Command::new(&binary)
        .status()
        .map(exit_code)
        .map_err(|err| format!("could not run {}: {err}", binary.display()))
}

fn build(project: &GrimoireProject, options: Options) -> Result<(), String> {
    if options.emit_c {
        let output = options
            .output
            .unwrap_or_else(|| format!("{}.c", project.name).into());
        let source = generate_project_c(project);
        if output == Path::new("-") {
            return write_stdout(&source);
        }
        return write_file(&output, &source);
    }
    let output = options.output.unwrap_or_else(|| {
        format!(
            "{}{}",
            project.entry_class.to_lowercase(),
            env::consts::EXE_SUFFIX
        )
        .into()
    });
    compile(project, &TempDir::create()?, &output)?;
    println!("✓ Built {}", output.display());
    Ok(())
}

fn svg(loaded: LoadedProject, options: Options) -> Result<(), String> {
    let LoadedProject {
        project,
        diagnostics,
    } = loaded;
    print_diagnostics(&diagnostics);
    let glyphs = options
        .glyphs
        .map(|path| fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display())))
        .transpose()?;
    let (svg, default_output) = if let Some(name) = options.class {
        let class = project
            .files
            .iter()
            .find(|class| class.class_name == name)
            .ok_or_else(|| format!("class {name} was not found"))?;
        let scene = build_class_scene(&project, &class.id);
        (
            render_class_scene_svg_with_payload(&scene, class, options.light, glyphs.as_deref())?,
            format!("{name}.svg"),
        )
    } else if project.files.is_empty() {
        return Err("no types available to render".into());
    } else if options.deploy || project.files.len() > 1 {
        let scene = build_deployment_scene(&project);
        (
            render_deployment_scene_svg_with_payload(
                &scene,
                &project,
                options.light,
                glyphs.as_deref(),
            )?,
            format!("{}_deployment.svg", project.name),
        )
    } else {
        let class = &project.files[0];
        let scene = build_class_scene(&project, &class.id);
        (
            render_class_scene_svg_with_payload(&scene, class, options.light, glyphs.as_deref())?,
            format!("{}.svg", class.class_name),
        )
    };
    let output = options.output.unwrap_or_else(|| default_output.into());
    write_file(&output, &svg)?;
    println!("✓ Wrote {}", output.display());
    Ok(())
}

const STARTER: [(&str, &str); 4] = [
    (
        "People.magie",
        r#"package school

class People {
    public string name

    new People(string name) {
        this.name = name
    }

    public func (People p) introduce() string => p.name
}
"#,
    ),
    (
        "Student.magie",
        r#"package school

class Student extends People {
    private int grade
    private string affiliation

    invariant grade >= 1 && grade <= 4 : "Grade must be between 1 and 4"

    new Student(string name, int grade, string affiliation) {
        this.name = name
        this.grade = grade
        this.affiliation = affiliation
    }
}
"#,
    ),
    (
        "StudentActions.magie",
        r#"package school

public func (Student s) updateGrade(int nextGrade) err {
    if nextGrade < 1 || nextGrade > 4 {
        return err("Grade must be between 1 and 4")
    }
    s.grade = nextGrade
    return nil
}

@override
public func (Student s) introduce() string =>
    $"Student: {s.name} ({s.affiliation}, grade {s.grade})"

public func (Student s) promote() err {
    s.updateGrade(s.grade + 1)?
    return nil
}
"#,
    ),
    (
        "Main.magie",
        r#"package school

public func main() int {
    People tarou = new Student("Tarou", 2, "Computer Science")
    var miram = new Student("Miram", 3, "Magick Engineering")
    var problem = miram.promote()
    if problem != nil {
        println(problem)
        return 1
    }

    List<People> members = [tarou, miram]
    for i, p in members {
        println($"[{i}] {p.introduce()}")
    }
    return 0
}
"#,
    ),
];

fn new_project(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut entries = fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    if entries.next().is_some() {
        return Err(format!("{} is not empty", dir.display()));
    }
    let mut created = Vec::new();
    for (name, source) in STARTER {
        let path = dir.join(name);
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            created.push(path.clone());
            file.write_all(source.as_bytes())
        })();
        if let Err(err) = result {
            for file in created {
                let _ = fs::remove_file(file);
            }
            return Err(format!("{}: {err}", path.display()));
        }
    }
    for file in created {
        println!("✓ Created {}", file.display());
    }
    for command in ["check", "run", "svg"] {
        println!("  magie {command} {:?}", dir);
    }
    Ok(())
}

fn dispatch(args: &[OsString]) -> Result<i32, String> {
    let (command, path, args) = match args {
        [] => {
            println!("{HELP}");
            return Ok(0);
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{HELP}");
            return Ok(0);
        }
        [arg] if arg == "--version" || arg == "-V" => {
            println!("magie {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        [arg] if arg == "lsp" => return lsp::run().map_err(|err| format!("lsp: {err}")),
        [arg, rest @ ..] => match arg.to_str() {
            Some("lsp") => return Err("lsp does not accept arguments".into()),
            Some(command @ ("run" | "build" | "check" | "svg" | "new")) => {
                let (path, args) = rest
                    .split_first()
                    .ok_or_else(|| format!("{command} requires a path"))?;
                (command, Path::new(path), args)
            }
            _ if Path::new(arg).exists() || arg.to_string_lossy().ends_with(".magie") => {
                ("run", Path::new(arg), rest)
            }
            _ => {
                return Err(format!(
                    "unknown command {}. See magie --help",
                    arg.to_string_lossy()
                ))
            }
        },
    };
    let options = parse_options(command, args)?;
    if command == "new" {
        new_project(path)?;
        return Ok(0);
    }
    let loaded = load_project_from_path(path)?;
    if command == "svg" {
        svg(loaded, options)?;
        return Ok(0);
    }

    let LoadedProject {
        project,
        mut diagnostics,
    } = loaded;
    diagnostics.extend(check_project(&project));
    print_diagnostics(&diagnostics);
    if diagnostics.iter().any(|d| d.severity == "error") {
        return Ok(1);
    }
    match command {
        "run" => return run(&project, options.interp),
        "build" => build(&project, options)?,
        "check" => println!("✓ OK ({} types checked)", project.files.len()),
        _ => unreachable!(),
    }
    Ok(0)
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let code = match dispatch(&args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("magie: {error}");
            1
        }
    };
    process::exit(code);
}
