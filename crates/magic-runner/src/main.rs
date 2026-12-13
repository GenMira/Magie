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
    let addr = std::env::var("MAGIC_RUNNER_ADDR").unwrap_or_else(|_| "127.0.0.1:3841".to_string());
    let listener = TcpListener::bind(&addr).expect("Failed to bind magic-runner address");
    println!("✦ magic-runner (local C compiler bridge) listening on http://{}", addr);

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

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1];

    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            content_length = rest.trim().parse().unwrap_or(0);
        }
    }

    if method == "OPTIONS" {
        send_response(&mut stream, "204 No Content", "");
        return;
    }

    if method == "GET" && path == "/api/health" {
        let compiler = detect_compiler().unwrap_or_else(|| "none".into());
        let body = format!("{{\"ok\":true,\"compiler\":\"{}\"}}", compiler);
        send_response(&mut stream, "200 OK", &body);
        return;
    }

    if method == "POST" && path == "/api/run" {
        let mut body_buf = vec![0u8; content_length.min(2 * 1024 * 1024)];
        if reader.read_exact(&mut body_buf).is_err() {
            send_response(&mut stream, "400 Bad Request", "{\"ok\":false,\"stderr\":\"Invalid body\"}");
            return;
        }
        let req: RunRequest = match serde_json::from_slice(&body_buf) {
            Ok(r) => r,
            Err(e) => {
                let resp = RunResponse {
                    ok: false,
                    stdout: String::new(),
                    stderr: format!("Invalid JSON: {}", e),
                    exit_code: 1,
                    compile_ms: 0,
                    run_ms: 0,
                    compiler: "clang".into(),
                };
                send_response(&mut stream, "400 Bad Request", &serde_json::to_string(&resp).unwrap());
                return;
            }
        };
        let resp = compile_and_run(&req.c_code);
        send_response(&mut stream, "200 OK", &serde_json::to_string(&resp).unwrap());
        return;
    }

    send_response(&mut stream, "404 Not Found", "{\"ok\":false,\"stderr\":\"Not found\"}");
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
                stderr: "clang or gcc not found in PATH".into(),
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
    let dir = std::env::temp_dir().join(format!("magic_run_{}_{}", std::process::id(), nonce));
    let _ = std::fs::create_dir_all(&dir);
    let src_path = dir.join("circle.c");
    let bin_path = dir.join("circle_bin");

    if let Err(e) = std::fs::write(&src_path, c_code) {
        return RunResponse {
            ok: false,
            stdout: String::new(),
            stderr: format!("Failed to write temp C file: {}", e),
            exit_code: 1,
            compile_ms: 0,
            run_ms: 0,
            compiler,
        };
    }

    let t0 = Instant::now();
    let compile_out = Command::new(&compiler)
        .arg("-std=c99")
        .arg("-O2")
        .arg(&src_path)
        .arg("-o")
        .arg(&bin_path)
        .output();
    let compile_ms = t0.elapsed().as_millis();

    let compile_out = match compile_out {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return RunResponse {
                ok: false,
                stdout: String::new(),
                stderr: format!("Failed to launch {}: {}", compiler, e),
                exit_code: 1,
                compile_ms,
                run_ms: 0,
                compiler,
            };
        }
    };

    if !compile_out.status.success() {
        let stderr = String::from_utf8_lossy(&compile_out.stderr).to_string();
        let _ = std::fs::remove_dir_all(&dir);
        return RunResponse {
            ok: false,
            stdout: String::new(),
            stderr,
            exit_code: compile_out.status.code().unwrap_or(1),
            compile_ms,
            run_ms: 0,
            compiler,
        };
    }

    // Execute compiled binary with 3-second timeout guard
    let t1 = Instant::now();
    let mut child = match Command::new(&bin_path)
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
                stderr: format!("Failed to run compiled binary: {}", e),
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
                stderr: "Execution timed out (3s limit exceeded)".into(),
                exit_code: 124,
                compile_ms,
                run_ms: t1.elapsed().as_millis(),
                compiler,
            };
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let output = child.wait_with_output();
    let run_ms = t1.elapsed().as_millis();
    let _ = std::fs::remove_dir_all(&dir);

    match output {
        Ok(out) => RunResponse {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            exit_code: out.status.code().unwrap_or(0),
            compile_ms,
            run_ms,
            compiler,
        },
        Err(e) => RunResponse {
            ok: false,
            stdout: String::new(),
            stderr: format!("Failed to read process output: {}", e),
            exit_code: 1,
            compile_ms,
            run_ms,
            compiler,
        },
    }
}

fn send_response(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
