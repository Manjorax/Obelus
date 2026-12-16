//! Prüft die Modellanbindung gegen einen kleinen lokalen Scheinserver: abgeschnittene Antworten,
//! zu große Anfragen und kaputtes JSON dürfen nicht die ganze Datei kosten.
use schwest_core::llm::{Detector, OpenAiEndpoint};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Antwortet je nach Länge des Dokuments: lange Stücke werden "abgeschnitten" (finish_reason length),
/// kurze liefern je eine Fundstelle pro Zeile mit "Name".
fn serve(limit: usize, mode: &'static str) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let body = loop {
                let n = stream.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_lowercase();
                    let len: usize = head.split("content-length:").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|v| v.parse().ok()).unwrap_or(0);
                    while buf.len() < pos + 4 + len {
                        let n = stream.read(&mut chunk).unwrap();
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    break buf[pos + 4..pos + 4 + len].to_vec();
                }
            };
            counter.fetch_add(1, Ordering::SeqCst);
            let request: Value = serde_json::from_slice(&body).unwrap();
            let doc: Value = serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
            let text = doc["dokument"].as_str().unwrap();
            let (status, reply) = if text.chars().count() > limit {
                match mode {
                    "length" => (200, json!({"choices": [{"finish_reason": "length", "message": {"content": "{\"stellen\":[{\"text\":\"Max Mustermann\",\"art\":\"person\"},{\"text\":\"12"}}]})),
                    "http400" => (400, json!({"error": "context"})),
                    _ => (200, json!({"choices": [{"finish_reason": "stop", "message": {"content": "{\"stellen\": [Ich habe"}}]})),
                }
            } else {
                let items: Vec<Value> = text.lines().filter(|l| l.contains("Name")).map(|l| json!({"text": l.trim(), "art": "person"})).collect();
                (200, json!({"choices": [{"finish_reason": "stop", "message": {"content": json!({"stellen": items}).to_string()}}]}))
            };
            let payload = reply.to_string();
            let status_line = if status == 200 { "200 OK" } else { "400 Bad Request" };
            write!(stream, "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}", payload.len()).unwrap();
        }
    });
    (url, calls)
}

fn document() -> String {
    (0..60).map(|i| if i % 10 == 0 { format!("Name {i}: Person Nummer {i} 1234,56") } else { format!("Betrag {i} 3863,97 34600,66 512,41") }).collect::<Vec<_>>().join("\n")
}

fn run(mode: &'static str) -> (Vec<String>, usize) {
    let (url, calls) = serve(400, mode);
    let endpoint = OpenAiEndpoint::new(&url, "test", "", true).unwrap();
    let found = endpoint.detect(&document()).expect("darf nicht abbrechen");
    (found.into_iter().map(|f| f.text).collect(), calls.load(Ordering::SeqCst))
}

#[test]
fn truncated_answers_are_split_and_retried() {
    let (found, calls) = run("length");
    assert!(calls > 3, "{calls}");
    // Alle sechs Zeilen mit "Name" wurden in kleineren Stücken gefunden (plus gerettete Teilfunde).
    for i in (0..60).step_by(10) {
        assert!(found.iter().any(|t| t.starts_with(&format!("Name {i}:"))), "Name {i} fehlt");
    }
}

#[test]
fn oversized_requests_are_split() {
    let (found, _) = run("http400");
    assert!(found.iter().any(|t| t.starts_with("Name 50:")));
}

#[test]
fn garbled_json_is_retried_in_smaller_pieces() {
    let (found, _) = run("garbled");
    assert!(found.iter().any(|t| t.starts_with("Name 0:")));
}

#[test]
fn unreachable_model_reports_clear_error() {
    let endpoint = OpenAiEndpoint::new("http://127.0.0.1:9/v1", "test", "", true).unwrap();
    let err = endpoint.detect("Text").unwrap_err().to_string();
    assert!(err.contains("antwortet nicht"), "{err}");
}
