// Port of app/webcal/main.blood — HTTP server & binary (Phase 6).

use crate::web::{dispatch, port_from_env, HttpRequest, Method};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

// ---------------------------------------------------------------------------
// HTTP request parsing (minimal GET/POST over TCP)
// ---------------------------------------------------------------------------

fn parse_request(buf: &[u8]) -> Option<HttpRequest> {
    let text = std::str::from_utf8(buf).ok()?;
    let first_line_end = text.find("\r\n")?;
    let first_line = &text[..first_line_end];
    let mut parts = first_line.split_whitespace();
    let method_str = parts.next()?;
    let target = parts.next()?;

    let method = match method_str {
        "GET" => Method::Get,
        "POST" => Method::Post,
        _ => return None, // unsupported method
    };

    let (path, query) = if let Some(qpos) = target.find('?') {
        (&target[..qpos], &target[qpos + 1..])
    } else {
        (target, "")
    };

    Some(HttpRequest {
        method,
        path: path.to_string(),
        query: query.to_string(),
    })
}

/// Handle a single client connection: read request, dispatch, write response.
fn handle_client(mut stream: TcpStream) {
    let mut buf = [0u8; 8192];
    let mut total = 0usize;

    // Read until we see the end of headers (\r\n\r\n) or the buffer is full.
    while total < buf.len() {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break, // connection closed
            Ok(n) => {
                total += n;
                if total >= 4 && buf[total - 4..total] == *b"\r\n\r\n" {
                    break;
                }
            }
            Err(_) => return,
        }
    }

    let req = match parse_request(&buf[..total]) {
        Some(r) => r,
        None => {
            // Malformed request — respond 400 and close.
            let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
            return;
        }
    };

    let res = dispatch(&req);

    let body_len = res.body.len();
    let mut out = String::new();
    out.push_str(&format!("HTTP/1.1 {}\r\n", res.status));
    if !res.content_type.is_empty() {
        out.push_str(&format!("Content-Type: {}\r\n", res.content_type));
    }
    out.push_str(&format!("Content-Length: {}\r\n", body_len));
    if !res.headers.is_empty() {
        out.push_str(&res.headers);
    }
    out.push_str("Connection: close\r\n");
    out.push_str("\r\n");

    let mut bytes = out.into_bytes();
    bytes.extend_from_slice(&res.body);
    let _ = stream.write_all(&bytes);
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

/// Accept loop: serve connections from `listener` forever. Never returns.
pub fn serve(listener: TcpListener) -> ! {
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                thread::spawn(move || {
                    handle_client(s);
                });
            }
            Err(e) => {
                eprintln!("error: failed to accept connection: {}", e);
            }
        }
    }
    unreachable!()
}

/// Entry point: resolve PORT, bind, and serve. Exits the process on unrecoverable
/// bind/listen errors.
pub fn run() -> ! {
    let port = match port_from_env() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: failed to resolve PORT: {}", e);
            std::process::exit(1i32);
        }
    };

    let addr = format!("0.0.0.0:{}", port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: failed to bind to {}: {}", addr, e);
            std::process::exit(1i32);
        }
    };

    eprintln!("webcal-rs listening on http://0.0.0.0:{}/", port);

    serve(listener)
}
