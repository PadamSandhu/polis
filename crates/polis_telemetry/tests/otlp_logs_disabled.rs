// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

mod common;

use common::MockCollector;

#[test]
fn otel_logs_exporter_none_turns_off_logs_and_keeps_traces() {
    polis_telemetry::shutdown();
    let collector = MockCollector::start();

    std::env::set_var(
        "OTEL_EXPORTER_OTLP_ENDPOINT",
        format!("http://{}", collector.addr),
    );
    std::env::set_var("OTEL_LOGS_EXPORTER", "none");
    std::env::remove_var("POLIS_OTEL_FILE");
    std::env::remove_var("POLIS_OTEL_CONSOLE");

    polis_telemetry::init("otlp-logs-disabled-test");

    tracing::warn!("outside span when logs disabled");
    tracing::info_span!("traced_op").in_scope(|| {
        tracing::info!("inside span when logs disabled");
    });

    polis_telemetry::shutdown();

    let (logs_requests, trace_requests) = collector.finish();
    assert!(
        logs_requests.is_empty(),
        "OTEL_LOGS_EXPORTER=none must not send any /v1/logs requests"
    );

    let spans: Vec<_> = trace_requests
        .iter()
        .flat_map(|req| &req.resource_spans)
        .flat_map(|rs| &rs.scope_spans)
        .flat_map(|ss| &ss.spans)
        .collect();
    assert!(
        spans.iter().any(|s| s.name == "traced_op"),
        "traces must still be exported when OTEL_LOGS_EXPORTER=none"
    );
}
