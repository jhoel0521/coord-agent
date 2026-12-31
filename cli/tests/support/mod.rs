//! Un tablero falso para las pruebas.
// Cada archivo de pruebas usa solo una parte.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::Value;

/// Lo que llegó al servidor: la ruta y el cuerpo.
pub type Log = Arc<Mutex<Vec<(String, Value)>>>;

/// Responde con lo que diga `answer`, que recibe la ruta y cuántas veces se pidió antes.
pub fn server(answer: impl Fn(&str, usize) -> (u16, Value) + Send + Sync + 'static) -> (String, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log: Log = Default::default();
    let (seen, answer) = (log.clone(), Arc::new(answer));
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (seen, answer) = (seen.clone(), answer.clone());
            thread::spawn(move || {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut path, mut length) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    if path.is_empty() {
                        path = line.split(' ').nth(1).unwrap_or_default().to_string();
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                if reader.read_exact(&mut body).is_err() {
                    return;
                }
                let before = {
                    let mut seen = seen.lock().unwrap();
                    let before = seen.iter().filter(|(p, _)| *p == path).count();
                    seen.push((path.clone(), serde_json::from_slice(&body).unwrap_or_default()));
                    before
                };
                let (status, body) = answer(&path, before);
                let body = body.to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (url, log)
}

/// Una dirección donde nadie escucha.
pub fn no_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

pub fn bodies(log: &Log, path: &str) -> Vec<Value> {
    log.lock().unwrap().iter().filter(|(p, _)| p == path).map(|(_, b)| b.clone()).collect()
}

