// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

#[test]
fn init_is_inert_when_no_sink_is_configured() {
    std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
    std::env::remove_var("OTEL_LOGS_EXPORTER");
    std::env::remove_var("POLIS_OTEL_CONSOLE");
    std::env::remove_var("POLIS_OTEL_FILE");

    polis_telemetry::init("inert-service");
    polis_telemetry::shutdown();
}
