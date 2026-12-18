// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use opentelemetry_proto::tonic::collector::logs::v1::ExportLogsServiceRequest;
use opentelemetry_proto::tonic::collector::trace::v1::ExportTraceServiceRequest;
use prost::Message;

pub struct MockCollector {
    pub addr: SocketAddr,
    stop: Arc<AtomicBool>,
    logs_requests: Arc<Mutex<Vec<ExportLogsServiceRequest>>>,
    trace_requests: Arc<Mutex<Vec<ExportTraceServiceRequest>>>,
    accept_thread: Option<JoinHandle<()>>,
}

impl MockCollector {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback collector");
        let addr = listener.local_addr().expect("collector local_addr");
        let stop = Arc::new(AtomicBool::new(false));
        let logs_requests = Arc::new(Mutex::new(Vec::new()));
        let trace_requests = Arc::new(Mutex::new(Vec::new()));

        let stop_flag = Arc::clone(&stop);
        let logs_sink = Arc::clone(&logs_requests);
        let traces_sink = Arc::clone(&trace_requests);

        let accept_thread = thread::spawn(move || {
            let mut handlers = Vec::new();
            while let Ok((stream, _)) = listener.accept() {
                if stop_flag.load(Ordering::Acquire) {
                    break;
                }
                let logs_sink = Arc::clone(&logs_sink);
                let traces_sink = Arc::clone(&traces_sink);
                handlers.push(thread::spawn(move || {
                    handle_connection(stream, &logs_sink, &traces_sink);
                }));
            }
            for handle in handlers {
                if let Err(payload) = handle.join() {
                    std::panic::resume_unwind(payload);
                }
            }
        });

        Self {
            addr,
            stop,
            logs_requests,
            trace_requests,
            accept_thread: Some(accept_thread),
        }
    }

    pub fn finish(
        mut self,
    ) -> (
        Vec<ExportLogsServiceRequest>,
        Vec<ExportTraceServiceRequest>,
    ) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.accept_thread.take() {
            handle.join().expect("collector thread join");
        }
        let logs = self.logs_requests.lock().expect("logs lock").clone();
        let traces = self.trace_requests.lock().expect("traces lock").clone();
        (logs, traces)
    }
}

fn handle_connection(
    mut stream: TcpStream,
    logs_sink: &Mutex<Vec<ExportLogsServiceRequest>>,
    traces_sink: &Mutex<Vec<ExportTraceServiceRequest>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let cloned = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut reader = BufReader::new(cloned);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .to_string();

    let mut content_length = 0usize;
    loop {
        let mut header_line = String::new();
        if reader.read_line(&mut header_line).unwrap_or(0) == 0 {
            return;
        }
        if header_line == "\r\n" || header_line == "\n" {
            break;
        }
        if let Some((name, value)) = header_line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }

    match path.as_str() {
        "/v1/logs" => {
            let decoded =
                ExportLogsServiceRequest::decode(body.as_slice()).expect("decode OTLP logs");
            logs_sink.lock().expect("logs lock").push(decoded);
        }
        "/v1/traces" => {
            let decoded =
                ExportTraceServiceRequest::decode(body.as_slice()).expect("decode OTLP traces");
            traces_sink.lock().expect("traces lock").push(decoded);
        }
        other => panic!("unexpected OTLP request path: {other}"),
    }

    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.flush();
}
