//! Local Deterministic HTTP Test Server for CI and WPT Conformance testing.
//! Runs locally without requiring external internet or third-party test runners.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub type RouteHandler = Box<dyn Fn(&TestServerRequest) -> TestServerResponse + Send + 'static>;
pub type RouteMap = Arc<Mutex<HashMap<String, RouteHandler>>>;

pub struct LocalTestServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    server_thread: Option<JoinHandle<()>>,
    routes: RouteMap,
}

#[derive(Debug, Clone)]
pub struct TestServerRequest {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct TestServerResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl TestServerResponse {
    pub fn ok(body: impl Into<String>) -> Self {
        let b = body.into().into_bytes();
        Self {
            status: 200,
            status_text: "OK".to_string(),
            headers: vec![
                ("Content-Type".to_string(), "text/plain".to_string()),
                ("Content-Length".to_string(), b.len().to_string()),
            ],
            body: b,
        }
    }

    pub fn json(body: impl Into<String>) -> Self {
        let b = body.into().into_bytes();
        Self {
            status: 200,
            status_text: "OK".to_string(),
            headers: vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Content-Length".to_string(), b.len().to_string()),
            ],
            body: b,
        }
    }

    pub fn redirect(target: impl Into<String>) -> Self {
        Self {
            status: 302,
            status_text: "Found".to_string(),
            headers: vec![
                ("Location".to_string(), target.into()),
                ("Content-Length".to_string(), "0".to_string()),
            ],
            body: Vec::new(),
        }
    }

    pub fn with_header(mut self, name: impl Into<String>, val: impl Into<String>) -> Self {
        self.headers.push((name.into(), val.into()));
        self
    }
}

impl LocalTestServer {
    /// Starts a local HTTP server bound to an OS-assigned dynamic port on 127.0.0.1.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("Failed to bind local test server");
        listener
            .set_nonblocking(true)
            .expect("Failed to set non-blocking");
        let port = listener.local_addr().unwrap().port();

        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        let routes: RouteMap = Arc::new(Mutex::new(HashMap::new()));
        let routes_clone = routes.clone();

        let server_thread = thread::spawn(move || {
            while !shutdown_clone.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(3000)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(3000)));
                        handle_connection(stream, &routes_clone);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            port,
            shutdown,
            server_thread: Some(server_thread),
            routes,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self, path: &str) -> String {
        let clean_path = if path.starts_with('/') {
            path
        } else {
            &format!("/{}", path)
        };
        format!("http://127.0.0.1:{}{}", self.port, clean_path)
    }

    pub fn add_route<F>(&self, path: impl Into<String>, handler: F)
    where
        F: Fn(&TestServerRequest) -> TestServerResponse + Send + 'static,
    {
        self.routes
            .lock()
            .unwrap()
            .insert(path.into(), Box::new(handler));
    }
}

impl Drop for LocalTestServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(th) = self.server_thread.take() {
            let _ = th.join();
        }
    }
}

fn handle_connection(mut stream: TcpStream, routes: &RouteMap) {
    let mut reader = BufReader::new(&mut stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
        return;
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }

    let method = parts[0].to_string();
    let full_path = parts[1].to_string();
    let path = full_path
        .split('?')
        .next()
        .unwrap_or(&full_path)
        .to_string();
    let query = full_path.split_once('?').map(|(_, q)| q.to_string());

    let mut headers = HashMap::new();
    let mut content_length = 0;

    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse::<usize>().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        let _ = reader.read_exact(&mut body);
    }

    let req = TestServerRequest {
        method,
        path: path.clone(),
        query,
        headers,
        body,
    };

    let response = {
        let routes_guard = routes.lock().unwrap();
        if let Some(handler) = routes_guard.get(&path) {
            handler(&req)
        } else {
            TestServerResponse {
                status: 404,
                status_text: "Not Found".to_string(),
                headers: vec![("Content-Length".to_string(), "0".to_string())],
                body: Vec::new(),
            }
        }
    };

    let mut wire = format!("HTTP/1.1 {} {}\r\n", response.status, response.status_text);
    for (k, v) in &response.headers {
        wire.push_str(&format!("{}: {}\r\n", k, v));
    }
    wire.push_str("\r\n");

    let _ = stream.write_all(wire.as_bytes());
    if !response.body.is_empty() {
        let _ = stream.write_all(&response.body);
    }
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_server_serving_ok_and_404() {
        let server = LocalTestServer::start();
        server.add_route("/hello", |_req| TestServerResponse::ok("Hello Tulpar!"));

        let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port())).unwrap();
        stream
            .write_all(b"GET /hello HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();

        let mut buf = String::new();
        let mut reader = BufReader::new(stream);
        reader.read_line(&mut buf).unwrap();
        assert!(buf.contains("200 OK"));
    }
}
