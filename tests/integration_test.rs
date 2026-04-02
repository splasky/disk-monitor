use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::time::Instant;

fn build_exporter() {
    let output = Command::new("cargo")
        .args(&["build", "--release"])
        .output()
        .expect("Failed to build binary");
    assert!(output.status.success(), "Build failed: {:?}", output.stderr);
}

fn start_exporter() -> Child {
    Command::new("./target/release/rust-disk-exporter")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("Failed to start binary")
}

fn wait_for_server(timeout_secs: u64) -> bool {
    let start = Instant::now();
    while start.elapsed().as_secs() < timeout_secs {
        if std::net::TcpStream::connect("127.0.0.1:9101").is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn send_http_request() -> String {
    let mut stream = std::net::TcpStream::connect("127.0.0.1:9101").unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();

    let request = "GET /metrics HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    stream.write_all(request.as_bytes()).unwrap();

    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => {
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    break;
                }
                panic!("Read error: {}", e);
            }
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

#[test]
fn test_binary_runs() {
    let output = Command::new("cargo")
        .args(&["build", "--release"])
        .output()
        .expect("Failed to build binary");

    assert!(output.status.success(), "Build failed: {:?}", output.stderr);
}

#[test]
fn test_metrics_endpoint() {
    build_exporter();
    let mut child = start_exporter();

    let server_ready = wait_for_server(10);
    assert!(server_ready, "Server did not become ready in time");

    let response = send_http_request();

    let _ = child.kill();
    let _ = child.wait();

    assert!(
        response.contains("HTTP/1.1 200 OK"),
        "Response should contain HTTP 200"
    );
    assert!(
        response.contains("text/plain"),
        "Response should be plain text"
    );
}
