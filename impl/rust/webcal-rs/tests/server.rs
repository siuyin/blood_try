// Integration tests for the WebCal HTTP server (Phase 6).
//
// Spins up a real TcpListener on an ephemeral port, serves in a background
// thread, and exercises routes over a real TcpStream connection.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use webcal_rs::server::serve;

fn send_request(port: u16, method: &str, target: &str) -> String {
    let addr = format!("127.0.0.1:{}", port);
    let mut stream = TcpStream::connect(&addr).expect("connect to test server");
    let request = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        method, target, port
    );
    stream.write_all(request.as_bytes()).expect("write request");

    let mut buf = Vec::new();
    loop {
        let mut tmp = [0u8; 4096];
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

fn status_line(response: &str) -> &str {
    response.lines().next().unwrap_or("")
}

fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        serve(listener);
    });
    // Give the server thread a moment to start accepting.
    thread::sleep(std::time::Duration::from_millis(50));
    port
}

#[test]
fn get_root_returns_html() {
    let port = start_server();
    let response = send_request(port, "GET", "/");
    assert!(status_line(&response).contains("200"));
    assert!(response.contains("Content-Type: text/html"));
    assert!(response.contains("<!DOCTYPE html>"));
    assert!(response.contains("WebCal"));
    assert!(response.contains("Generate PDF"));
}

#[test]
fn get_style_css_returns_css() {
    let port = start_server();
    let response = send_request(port, "GET", "/style.css");
    assert!(status_line(&response).contains("200"));
    assert!(response.contains("Content-Type: text/css"));
    assert!(response.contains("--ui-border-width: 0.33px;"));
}

#[test]
fn get_script_js_returns_js() {
    let port = start_server();
    let response = send_request(port, "GET", "/script.js");
    assert!(status_line(&response).contains("200"));
    assert!(response.contains("Content-Type: text/javascript"));
    assert!(response.contains("updateBooklet"));
}

#[test]
fn get_unknown_path_returns_404() {
    let port = start_server();
    let response = send_request(port, "GET", "/nope");
    assert!(status_line(&response).contains("404"));
}

#[test]
fn post_to_root_returns_405() {
    let port = start_server();
    let response = send_request(port, "POST", "/");
    assert!(status_line(&response).contains("405"));
}

#[test]
fn get_generate_pdf_defaults_returns_pdf() {
    let port = start_server();
    let response = send_request(port, "GET", "/generate-pdf");
    assert!(status_line(&response).contains("200"));
    assert!(response.contains("Content-Type: application/pdf"));
    assert!(response.contains("Content-Disposition"));
    assert!(response.contains("attachment"));
    assert!(response.contains("webcal-"));
    let body_start = response.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
    let body = &response[body_start..];
    assert!(body.contains("%PDF-1.4"));
    assert!(body.contains("%%EOF"));
}

#[test]
fn get_generate_pdf_with_options() {
    let port = start_server();
    let response = send_request(
        port,
        "GET",
        "/generate-pdf?month=6&year=2025&color=1&morning=1&afternoon=1&night=1&booklet=1&what=whole-year",
    );
    assert!(status_line(&response).contains("200"));
    assert!(response.contains("Content-Type: application/pdf"));
    let body_start = response.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
    let body = &response[body_start..];
    assert!(body.contains("%PDF-1.4"));
}
