use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use mazie_debug::{runtime_for_mode, DebugSession};

fn main() {
    let addr = std::env::var("MAZIE_DEBUG_ADDR").unwrap_or_else(|_| "127.0.0.1:7878".to_string());
    let listener = TcpListener::bind(&addr).unwrap_or_else(|error| {
        eprintln!("could not bind {addr}: {error}");
        std::process::exit(1);
    });
    eprintln!("mazie-debug-server listening on http://{addr}");

    let sessions: Arc<Mutex<HashMap<String, Arc<DebugSession>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle(stream, &sessions),
            Err(error) => eprintln!("connection failed: {error}"),
        }
    }
}

fn handle(mut stream: TcpStream, sessions: &Mutex<HashMap<String, Arc<DebugSession>>>) {
    let mut buf = vec![0_u8; 8192];
    let read = match stream.read(&mut buf) {
        Ok(0) | Err(_) => return,
        Ok(n) => n,
    };
    let request = String::from_utf8_lossy(&buf[..read]);
    let mut lines = request.split("\r\n");
    let start = lines.next().unwrap_or("");
    let mut parts = start.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let body = request.split("\r\n\r\n").nth(1).unwrap_or("").trim();

    let (status, payload) = route(method, path, body, sessions);
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

fn route(
    method: &str,
    path: &str,
    body: &str,
    sessions: &Mutex<HashMap<String, Arc<DebugSession>>>,
) -> (&'static str, String) {
    match (method, path) {
        ("GET", "/health") => ("200 OK", "{\"ok\":true}".to_string()),
        ("GET", "/traces") => {
            let sessions = sessions.lock().unwrap();
            let mut out = String::from("{");
            for (index, (mode, session)) in sessions.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('"');
                out.push_str(mode);
                out.push_str("\":");
                out.push_str(&session.snapshot_json());
            }
            out.push('}');
            ("200 OK", out)
        }
        ("POST", "/eval") => eval(body, sessions),
        ("POST", "/clear") => {
            let sessions = sessions.lock().unwrap();
            for session in sessions.values() {
                session.clear();
            }
            ("200 OK", "{\"cleared\":true}".to_string())
        }
        _ => ("404 Not Found", "{\"error\":\"not found\"}".to_string()),
    }
}

fn eval(body: &str, sessions: &Mutex<HashMap<String, Arc<DebugSession>>>) -> (&'static str, String) {
    let fields = parse_fields(body);
    let mode = fields.get("mode").map(String::as_str).unwrap_or("mazie");
    let op = fields.get("op").map(String::as_str).unwrap_or("");
    let left = fields.get("left").and_then(|value| parse_f64(value));
    let right = fields.get("right").and_then(|value| parse_f64(value));

    let (Some(left), Some(right)) = (left, right) else {
        return (
            "400 Bad Request",
            "{\"error\":\"left and right must be numbers\"}".to_string(),
        );
    };

    if runtime_for_mode(mode).is_none() {
        return (
            "400 Bad Request",
            "{\"error\":\"mode must be mazie, finite, strict, or ieee\"}".to_string(),
        );
    }

    let session = {
        let mut sessions = sessions.lock().unwrap();
        sessions
            .entry(mode.to_string())
            .or_insert_with(|| DebugSession::new(runtime_for_mode(mode).unwrap()))
            .clone()
    };

    let result = match op {
        "add" => session.add(session.n(left), session.n(right)),
        "div" => session.div(session.n(left), session.n(right)),
        _ => {
            return (
                "400 Bad Request",
                "{\"error\":\"op must be add or div\"}".to_string(),
            );
        }
    };

    let status = if result.is_ok() { "200 OK" } else { "200 OK" };
    (status, session.snapshot_json())
}

fn parse_fields(body: &str) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    for pair in body.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            fields.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    fields
}

fn parse_f64(value: &str) -> Option<f64> {
    match value {
        "nan" | "NaN" => Some(f64::NAN),
        "inf" | "+inf" | "infinity" => Some(f64::INFINITY),
        "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
        other => other.parse().ok(),
    }
}
