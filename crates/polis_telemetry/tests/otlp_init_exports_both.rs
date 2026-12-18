// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opentelemetry_proto::tonic::common::v1::any_value::Value;
use opentelemetry_proto::tonic::logs::v1::LogRecord;

use common::MockCollector;

fn body_value(record: &LogRecord) -> Option<&Value> {
    record.body.as_ref()?.value.as_ref()
}

#[test]
fn init_exports_traces_and_logs_and_keeps_trace_file_unchanged() {
    let collector = MockCollector::start();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let file_path = std::env::temp_dir().join(format!("polis-init-both-{nanos}.jsonl"));

    std::env::set_var(
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        format!("http://{}/", collector.addr),
    );
    std::env::remove_var("OTEL_LOGS_EXPORTER");
    std::env::remove_var("OTEL_SERVICE_NAME");
    std::env::remove_var("POLIS_OTEL_CONSOLE");
    std::env::set_var("POLIS_OTEL_FILE", &file_path);

    polis_telemetry::init("polis-init-service");

    tracing::info!("startup outside span");
    tracing::info_span!("init_span").in_scope(|| {
        tracing::info!("work inside span");
    });

    polis_telemetry::shutdown();

    let (logs_requests, trace_requests) = collector.finish();

    let records: Vec<&LogRecord> = logs_requests
        .iter()
        .flat_map(|req| &req.resource_logs)
        .flat_map(|rl| &rl.scope_logs)
        .flat_map(|sl| &sl.log_records)
        .collect();
    let bodies: Vec<Option<&Value>> = records.iter().map(|r| body_value(r)).collect();
    let startup = Value::StringValue("startup outside span".to_string());
    let work = Value::StringValue("work inside span".to_string());
    assert_eq!(bodies, vec![Some(&startup), Some(&work)]);

    let spans: Vec<_> = trace_requests
        .iter()
        .flat_map(|req| &req.resource_spans)
        .flat_map(|rs| &rs.scope_spans)
        .flat_map(|ss| &ss.spans)
        .collect();
    assert!(spans.iter().any(|s| s.name == "init_span"));

    let file_contents = (0..50)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(10));
            std::fs::read_to_string(&file_path)
                .ok()
                .filter(|s| s.contains("startup outside span") && s.contains("work inside span"))
        })
        .unwrap_or_default();
    let _ = std::fs::remove_file(&file_path);
    assert!(file_contents.contains("startup outside span"));
    assert!(file_contents.contains("work inside span"));
}
