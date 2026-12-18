// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

mod common;

use opentelemetry_proto::tonic::common::v1::{any_value::Value, KeyValue};
use opentelemetry_proto::tonic::logs::v1::{LogRecord, SeverityNumber};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::Layer;

use common::MockCollector;

fn find_attr<'a>(attrs: &'a [KeyValue], key: &str) -> Option<&'a Value> {
    attrs
        .iter()
        .find(|kv| kv.key == key)
        .and_then(|kv| kv.value.as_ref())
        .and_then(|any| any.value.as_ref())
}

fn body_value(record: &LogRecord) -> Option<&Value> {
    record.body.as_ref()?.value.as_ref()
}

fn is_empty_id(bytes: &[u8]) -> bool {
    bytes.is_empty() || bytes.iter().all(|&b| b == 0)
}

#[test]
fn exports_tracing_events_as_otlp_log_records_with_resource_and_trace_context() {
    let collector = MockCollector::start();

    std::env::set_var(
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        format!("http://{}", collector.addr),
    );
    std::env::set_var("OTEL_SERVICE_NAME", "otlp-logs-test");
    std::env::remove_var("OTEL_LOGS_EXPORTER");
    std::env::remove_var("POLIS_OTEL_FILE");
    std::env::remove_var("POLIS_OTEL_CONSOLE");

    let _ = tracing_log::LogTracer::init();
    let export = polis_telemetry::layers("fallback-service").expect("OTLP export layers");
    let subscriber = tracing_subscriber::registry().with(export.with_filter(LevelFilter::DEBUG));
    tracing::subscriber::set_global_default(subscriber).expect("install global subscriber");

    tracing::warn!(
        component = "startup",
        port = 4318_i64,
        ready = true,
        "listener starting outside span"
    );

    tracing::info_span!("handle_request", request_id = "req-42").in_scope(|| {
        tracing::info!(peer = "did:key:z6MkTest", "accepted request inside span");
    });

    tracing::error!(target: "opentelemetry", "internal opentelemetry event");
    tracing::error!(target: "opentelemetry_sdk::logs", "internal sdk event");
    tracing::error!(target: "opentelemetry_otlp", "internal otlp event");
    tracing::warn!(target: "reqwest::connect", "reqwest tracing event");
    tracing::warn!(target: "hyper::proto::h1", "hyper tracing event");
    tracing::warn!(target: "hyper_util::client::legacy", "hyper_util tracing event");
    tracing::warn!(target: "h2::codec", "h2 tracing event");
    tracing::warn!(target: "rustls::client", "rustls tracing event");
    log::warn!(target: "reqwest::connect", "bridged reqwest diagnostic");
    log::warn!(target: "rustls_platform_verifier", "bridged verifier diagnostic");

    polis_telemetry::shutdown();
    polis_telemetry::shutdown();

    let (logs_requests, trace_requests) = collector.finish();
    assert!(!logs_requests.is_empty());

    for req in &logs_requests {
        for resource_logs in &req.resource_logs {
            let resource = resource_logs.resource.as_ref().expect("resource present");
            assert_eq!(
                find_attr(&resource.attributes, "service.name"),
                Some(&Value::StringValue("otlp-logs-test".to_string()))
            );
            assert_eq!(
                find_attr(&resource.attributes, "service.namespace"),
                Some(&Value::StringValue("polis".to_string()))
            );
            assert_eq!(
                find_attr(&resource.attributes, "service.version"),
                Some(&Value::StringValue(env!("CARGO_PKG_VERSION").to_string()))
            );
            assert_eq!(
                find_attr(&resource.attributes, "telemetry.sdk.language"),
                Some(&Value::StringValue("rust".to_string()))
            );
        }
    }

    let records: Vec<&LogRecord> = logs_requests
        .iter()
        .flat_map(|req| &req.resource_logs)
        .flat_map(|rl| &rl.scope_logs)
        .flat_map(|sl| &sl.log_records)
        .collect();
    assert_eq!(records.len(), 2);

    let outside_body = Value::StringValue("listener starting outside span".to_string());
    let outside = records
        .iter()
        .copied()
        .find(|r| body_value(r) == Some(&outside_body))
        .expect("outside-span log record");
    assert_eq!(outside.severity_number, SeverityNumber::Warn as i32);
    assert_eq!(outside.severity_text, "WARN");
    assert_eq!(
        find_attr(&outside.attributes, "component"),
        Some(&Value::StringValue("startup".to_string()))
    );
    assert_eq!(
        find_attr(&outside.attributes, "port"),
        Some(&Value::IntValue(4318))
    );
    assert_eq!(
        find_attr(&outside.attributes, "ready"),
        Some(&Value::BoolValue(true))
    );
    assert!(is_empty_id(&outside.trace_id));
    assert!(is_empty_id(&outside.span_id));

    let inside_body = Value::StringValue("accepted request inside span".to_string());
    let inside = records
        .iter()
        .copied()
        .find(|r| body_value(r) == Some(&inside_body))
        .expect("inside-span log record");
    assert_eq!(inside.severity_number, SeverityNumber::Info as i32);
    assert_eq!(inside.severity_text, "INFO");
    assert_eq!(
        find_attr(&inside.attributes, "peer"),
        Some(&Value::StringValue("did:key:z6MkTest".to_string()))
    );
    assert_eq!(inside.trace_id.len(), 16);
    assert_eq!(inside.span_id.len(), 8);
    assert!(!is_empty_id(&inside.trace_id));
    assert!(!is_empty_id(&inside.span_id));

    let spans: Vec<_> = trace_requests
        .iter()
        .flat_map(|req| &req.resource_spans)
        .flat_map(|rs| &rs.scope_spans)
        .flat_map(|ss| &ss.spans)
        .collect();
    let exported_span = spans
        .iter()
        .copied()
        .find(|s| s.name == "handle_request")
        .expect("exported handle_request span");
    assert_eq!(inside.trace_id, exported_span.trace_id);
    assert_eq!(inside.span_id, exported_span.span_id);
    assert!(!exported_span.events.is_empty());
}
