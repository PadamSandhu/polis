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

fn body_str(record: &LogRecord) -> Option<&str> {
    match record.body.as_ref()?.value.as_ref()? {
        Value::StringValue(s) => Some(s.as_str()),
        _ => None,
    }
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

    // 1. Event outside any span (startup/shutdown path).
    tracing::warn!(
        component = "startup",
        port = 4318_i64,
        ready = true,
        "listener starting outside span"
    );

    // 2. Event inside a span running on a multi-threaded Tokio runtime.
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let span = tracing::info_span!("handle_request", request_id = "req-42");
        let _enter = span.enter();
        tracing::info!(peer = "did:key:z6MkTest", "accepted request inside span");
    });

    // 3. Self-logging targets (both native tracing events and log-bridged records)
    // must be filtered out of the logs bridge so the OTLP client never logs about itself.
    tracing::error!(target: "opentelemetry", "internal opentelemetry event");
    tracing::error!(target: "opentelemetry_sdk::logs", "internal sdk event");
    tracing::error!(target: "opentelemetry-otlp", "internal hyphenated otlp event");
    tracing::error!(target: "opentelemetry-http", "internal hyphenated http event");
    tracing::warn!(target: "reqwest::connect", "reqwest tracing event");
    tracing::warn!(target: "hyper::proto::h1", "hyper tracing event");
    tracing::warn!(target: "hyper_util::client::legacy", "hyper_util tracing event");
    tracing::warn!(target: "h2::codec", "h2 tracing event");
    tracing::warn!(target: "tonic::transport", "tonic tracing event");
    tracing::warn!(target: "tower::buffer", "tower tracing event");
    tracing::warn!(target: "rustls::client", "rustls tracing event");
    log::warn!(target: "reqwest::connect", "bridged log record from reqwest");
    log::warn!(target: "rustls_platform_verifier", "bridged log record from verifier");

    // 4. Flush pending batched spans and log records before exit, and confirm a
    // second shutdown call is harmless.
    polis_telemetry::shutdown();
    polis_telemetry::shutdown();

    let (logs_requests, trace_requests) = collector.finish();
    assert!(
        !logs_requests.is_empty(),
        "expected at least one POST /v1/logs request after shutdown()"
    );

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

    let bodies: Vec<Option<&str>> = records.iter().map(|r| body_str(r)).collect();
    assert_eq!(
        records.len(),
        2,
        "expected only the 2 application events, got: {bodies:?}"
    );

    let outside = records
        .iter()
        .copied()
        .find(|r| body_str(r) == Some("listener starting outside span"))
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
    assert!(
        is_empty_id(&outside.trace_id),
        "outside-span log record must not carry a trace_id"
    );
    assert!(
        is_empty_id(&outside.span_id),
        "outside-span log record must not carry a span_id"
    );

    let inside = records
        .iter()
        .copied()
        .find(|r| body_str(r) == Some("accepted request inside span"))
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
    assert_eq!(
        inside.trace_id, exported_span.trace_id,
        "in-span log record trace_id must match the enclosing span"
    );
    assert_eq!(
        inside.span_id, exported_span.span_id,
        "in-span log record span_id must match the enclosing span"
    );
    assert!(
        !exported_span.events.is_empty(),
        "in-span events remain attached to the exported span for trace views"
    );
}
