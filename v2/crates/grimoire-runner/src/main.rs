use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct RunRequest {
    c_code: String,
}

#[derive(Serialize)]
struct RunResponse {
    ok: bool,
    stdout: String,
    stderr: String,
    exit_code: i32,
    compile_ms: u128,
    run_ms: u128,
    compiler: String,
}

fn main() {
    let addr =
        std::env::var("GRIMOIRE_RUNNER_ADDR").unwrap_or_else(|_| "127.0.0.1:3842".to_string());
    let listener = TcpListener::bind(&addr).expect("Failed to bind grimoire-runner address");
    println!("✦ grimoire-runner (v2 C99 bridge) listening on http://{}", addr);

    for stream in listener.incoming() {
        if let Ok(stream) = stream {
            std::thread::spawn(|| handle_client(stream));
        }
    }
}

fn handle_client(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).is_err() {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let (method, path) = (parts[0], parts[1]);
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            content_length = rest.trim().parse().unwrap_or(0);
        }
    }
    if method == "OPTIONS" {
        send(&mut stream, "204 No Content", "");
        return;
    }
    if method == "GET" && path == "/api/health" {
        let compiler = detect_compiler().unwrap_or_else(|| "none".into());
        send(
            &mut stream,
            "200 OK",
            &format!("{{\"ok\":true,\"compiler\":\"{}\"}}", compiler),
        );
        return;
    }
    if method == "POST" && path == "/api/run" {
        let mut buf = vec![0u8; content_length.min(2 * 1024 * 1024)];
        if reader.read_exact(&mut buf).is_err() {
            send(&mut stream, "400 Bad Request", "{\"ok\":false}");
            return;
        }
        let req: RunRequest = match serde_json::from_slice(&buf) {
            Ok(r) => r,
            Err(e) => {
                send(
                    &mut stream,
                    "400 Bad Request",
                    &format!("{{\"ok\":false,\"stderr\":\"{}\"}}", e),
                );
                return;
            }
        };
        let resp = compile_and_run(&req.c_code);
        send(&mut stream, "200 OK", &serde_json::to_string(&resp).unwrap());
        return;
    }
    send(&mut stream, "404 Not Found", "{\"ok\":false}");
}

fn detect_compiler() -> Option<String> {
    for bin in ["clang", "gcc"] {
        if Command::new(bin)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some(bin.to_string());
        }
    }
    None
}

fn compile_and_run(c_code: &str) -> RunResponse {
    let compiler = match detect_compiler() {
        Some(c) => c,
        None => {
            return RunResponse {
                ok: false,
                stdout: String::new(),
                stderr: "clang/gcc not found".into(),
                exit_code: 1,
                compile_ms: 0,
                run_ms: 0,
                compiler: "none".into(),
            }
        }
    };
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("grimoire_v2_run_{}_{}", std::process::id(), nonce));
    let _ = std::fs::create_dir_all(&dir);
    let src = dir.join("grimoire.c");
    let bin = dir.join("grimoire_bin");
    let _ = std::fs::write(&src, c_code);

    let t0 = Instant::now();
    let comp = Command::new(&compiler)
        .args(["-std=c99", "-O2"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output();
    let compile_ms = t0.elapsed().as_millis();

    let comp = match comp {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return RunResponse {
                ok: false,
                stdout: String::new(),
                stderr: e.to_string(),
                exit_code: 1,
                compile_ms,
                run_ms: 0,
                compiler,
            };
        }
    };
    if !comp.status.success() {
        let stderr = String::from_utf8_lossy(&comp.stderr).to_string();
        let _ = std::fs::remove_dir_all(&dir);
        return RunResponse {
            ok: false,
            stdout: String::new(),
            stderr,
            exit_code: comp.status.code().unwrap_or(1),
            compile_ms,
            run_ms: 0,
            compiler,
        };
    }

    let t1 = Instant::now();
    let mut child = match Command::new(&bin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return RunResponse {
                ok: false,
                stdout: String::new(),
                stderr: e.to_string(),
                exit_code: 1,
                compile_ms,
                run_ms: 0,
                compiler,
            };
        }
    };
    let timeout = Duration::from_secs(3);
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        if t1.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&dir);
            return RunResponse {
                ok: false,
                stdout: String::new(),
                stderr: "Timed out (3s)".into(),
                exit_code: 124,
                compile_ms,
                run_ms: t1.elapsed().as_millis(),
                compiler,
            };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output();
    let run_ms = t1.elapsed().as_millis();
    let _ = std::fs::remove_dir_all(&dir);

    match out {
        Ok(o) => RunResponse {
            ok: o.status.success(),
            stdout: String::from_utf8_lossy(&o.stdout).to_string(),
            stderr: String::from_utf8_lossy(&o.stderr).to_string(),
            exit_code: o.status.code().unwrap_or(0),
            compile_ms,
            run_ms,
            compiler,
        },
        Err(e) => RunResponse {
            ok: false,
            stdout: String::new(),
            stderr: e.to_string(),
            exit_code: 1,
            compile_ms,
            run_ms,
            compiler,
        },
    }
}

fn send(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
