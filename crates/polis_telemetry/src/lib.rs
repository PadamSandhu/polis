// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};

use opentelemetry::trace::TracerProvider;
use opentelemetry::KeyValue;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{logs, trace, Resource};
use tracing::Subscriber;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

static INIT: Once = Once::new();
static PROVIDER: OnceLock<trace::SdkTracerProvider> = OnceLock::new();
static LOGGER_PROVIDER: OnceLock<logs::SdkLoggerProvider> = OnceLock::new();
static FILE_GUARD: OnceLock<tracing_appender::non_blocking::WorkerGuard> = OnceLock::new();

pub fn init(service_name: &str) {
    INIT.call_once(|| {
        let config = load_config(service_name);

        if !telemetry_enabled(
            &config.otlp_endpoint,
            config.console_enabled,
            config.file_path.as_deref(),
        ) {
            return;
        }

        let fmt_layer = config.console_enabled.then(tracing_subscriber::fmt::layer);

        let subscriber = tracing_subscriber::registry()
            .with(export_layers(&config))
            .with(fmt_layer);

        let _ = tracing::subscriber::set_global_default(subscriber);
    });
}

/// What [`init`] installs apart from console output, for a binary that builds
/// its own subscriber: OTLP trace and log export when
/// `OTEL_EXPORTER_OTLP_ENDPOINT` is set (`OTEL_LOGS_EXPORTER=none` disables the
/// logs signal), and the JSON trace file when `POLIS_OTEL_FILE` is. `None` when
/// neither is.
///
/// Call this or [`init`], once per process, and [`shutdown`] on the way out.
pub fn layers<S>(service_name: &str) -> Option<Box<dyn Layer<S> + Send + Sync>>
where
    S: Subscriber + for<'span> LookupSpan<'span> + Send + Sync,
{
    export_layers(&load_config(service_name))
}

fn build_resource(service_name: &str) -> Resource {
    Resource::builder()
        .with_attributes([
            KeyValue::new("service.name", service_name.to_string()),
            KeyValue::new("service.namespace", "polis"),
            KeyValue::new("service.version", env!("CARGO_PKG_VERSION")),
            KeyValue::new("telemetry.sdk.language", "rust"),
        ])
        .build()
}

fn export_layers<S>(config: &TelemetryConfig) -> Option<Box<dyn Layer<S> + Send + Sync>>
where
    S: Subscriber + for<'span> LookupSpan<'span> + Send + Sync,
{
    let (trace_layer, logs_layer) = if !config.otlp_endpoint.is_empty() {
        let resource = build_resource(&config.service_name);

        let trace_layer = build_provider(&config.otlp_endpoint, resource.clone()).map(|provider| {
            let tracer = provider.tracer("polis.telemetry");
            let _ = PROVIDER.set(provider);
            tracing_opentelemetry::layer().with_tracer(tracer)
        });

        let logs_layer = if config.logs_enabled {
            build_logger_provider(&config.otlp_endpoint, resource).map(|provider| {
                let bridge = OpenTelemetryTracingBridge::new(&provider);
                let _ = LOGGER_PROVIDER.set(provider);
                FilteredLogsLayer(bridge)
            })
        } else {
            None
        };

        (trace_layer, logs_layer)
    } else {
        (None, None)
    };

    let file_layer = config.file_path.as_ref().and_then(|path| {
        let (dir, file_name) = resolve_trace_path(path)?;
        if std::fs::create_dir_all(&dir).is_err() {
            return None;
        }

        let appender = tracing_appender::rolling::never(dir, file_name);
        let (non_blocking, guard) = tracing_appender::non_blocking(appender);
        let _ = FILE_GUARD.set(guard);

        Some(
            tracing_subscriber::fmt::layer()
                .json()
                .with_current_span(true)
                .with_span_list(true)
                .with_ansi(false)
                .with_writer(non_blocking),
        )
    });

    // Compose only the present layers: `Layer::and_then(Some(_), None)` over
    // `Registry` picks up `Option::None`'s `LevelFilter::OFF` max-level hint
    // once boxed, which would silence `init` when `POLIS_OTEL_FILE` is unset.
    let otel_layer: Option<Box<dyn Layer<S> + Send + Sync>> = match (trace_layer, logs_layer) {
        (Some(trace), Some(logs)) => Some(Box::new(trace.and_then(logs))),
        (Some(trace), None) => Some(Box::new(trace)),
        (None, Some(logs)) => Some(Box::new(logs)),
        (None, None) => None,
    };

    match (otel_layer, file_layer) {
        (Some(otel), Some(file)) => Some(Box::new(otel.and_then(file))),
        (Some(otel), None) => Some(otel),
        (None, Some(file)) => Some(Box::new(file)),
        (None, None) => None,
    }
}

/// Suppresses events emitted by OpenTelemetry and the HTTP transport crates so
/// the OTLP log exporter does not recursively export events about its own HTTP
/// requests, while leaving other layers (such as console output) untouched.
struct FilteredLogsLayer<L>(L);

impl<S, L> Layer<S> for FilteredLogsLayer<L>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    L: Layer<S>,
{
    fn on_layer(&mut self, subscriber: &mut S) {
        self.0.on_layer(subscriber);
    }

    fn on_event(&self, event: &tracing::Event<'_>, ctx: Context<'_, S>) {
        if event_from_exporter(event) {
            return;
        }
        self.0.on_event(event, ctx);
    }
}

fn event_from_exporter(event: &tracing::Event<'_>) -> bool {
    let target = event.metadata().target();
    if is_exporter_target(target) {
        return true;
    }
    if target == "log" {
        let mut visitor = LogTargetVisitor { suppressed: false };
        event.record(&mut visitor);
        return visitor.suppressed;
    }
    false
}

struct LogTargetVisitor {
    suppressed: bool,
}

impl tracing::field::Visit for LogTargetVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "log.target" && is_exporter_target(value) {
            self.suppressed = true;
        }
    }

    fn record_debug(&mut self, _field: &tracing::field::Field, _value: &dyn std::fmt::Debug) {}
}

fn matches_crate_target(target: &str, crate_name: &str) -> bool {
    target == crate_name
        || target
            .strip_prefix(crate_name)
            .is_some_and(|rest| rest.starts_with("::"))
}

fn is_exporter_target(target: &str) -> bool {
    if target == "opentelemetry"
        || target.strip_prefix("opentelemetry").is_some_and(|rest| {
            rest.starts_with("::") || rest.starts_with('_') || rest.starts_with('-')
        })
    {
        return true;
    }

    const TRANSPORT_CRATES: &[&str] = &[
        "reqwest",
        "hyper",
        "hyper_util",
        "hyper-util",
        "hyper_rustls",
        "hyper-rustls",
        "h2",
        "rustls",
        "rustls_platform_verifier",
        "rustls-platform-verifier",
        "tonic",
        "tower",
        "tower_http",
        "tower-http",
    ];
    TRANSPORT_CRATES
        .iter()
        .any(|crate_name| matches_crate_target(target, crate_name))
}

/// OTEL_EXPORTER_OTLP_ENDPOINT is a base URL per the OpenTelemetry spec, and
/// 0.24 appended the signal path itself. 0.32 takes the full URL, so a base
/// endpoint has to be completed here or spans go nowhere.
/// Build the OTLP provider for an endpoint.
///
/// Batched, not simple: export runs on its own thread, so it neither needs a
/// reactor at startup nor blocks inside one when a span ends in async code.
/// Nothing here touches the network — that starts when spans are exported.
fn build_provider(endpoint: &str, resource: Resource) -> Option<trace::SdkTracerProvider> {
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(traces_endpoint(endpoint))
        .build()
        .ok()?;

    Some(
        trace::SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(resource)
            .build(),
    )
}

/// Build the OTLP logger provider for an endpoint, batched on its own thread
/// like [`build_provider`].
fn build_logger_provider(endpoint: &str, resource: Resource) -> Option<logs::SdkLoggerProvider> {
    let exporter = opentelemetry_otlp::LogExporter::builder()
        .with_http()
        .with_endpoint(logs_endpoint(endpoint))
        .build()
        .ok()?;

    Some(
        logs::SdkLoggerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(resource)
            .build(),
    )
}

/// Flush and stop the OTLP trace and log exporters.
///
/// Batched export means spans and log records still in the queue are lost if
/// the process just exits, so anything that calls [`init`] or [`layers`] should
/// call this on the way out.
pub fn shutdown() {
    if let Some(provider) = PROVIDER.get() {
        if let Err(err) = provider.shutdown() {
            tracing::debug!(%err, "telemetry shutdown failed");
        }
    }
    if let Some(provider) = LOGGER_PROVIDER.get() {
        if let Err(err) = provider.shutdown() {
            tracing::debug!(%err, "log telemetry shutdown failed");
        }
    }
}

fn traces_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim_end_matches('/');
    let base = trimmed.strip_suffix("/v1/logs").unwrap_or(trimmed);
    if base.ends_with("/v1/traces") {
        base.to_string()
    } else {
        format!("{base}/v1/traces")
    }
}

fn logs_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim_end_matches('/');
    let base = trimmed.strip_suffix("/v1/traces").unwrap_or(trimmed);
    if base.ends_with("/v1/logs") {
        base.to_string()
    } else {
        format!("{base}/v1/logs")
    }
}

fn logs_export_enabled() -> bool {
    !env::var("OTEL_LOGS_EXPORTER").is_ok_and(|value| value.trim().eq_ignore_ascii_case("none"))
}

fn parse_bool_env(key: &str) -> bool {
    let value = env::var(key)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    matches!(value.as_str(), "1" | "true" | "yes")
}

fn normalize_file_path(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn resolve_trace_path(path: &str) -> Option<(PathBuf, String)> {
    let trace_path = Path::new(path);
    let dir = trace_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let file_name = trace_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("traces.jsonl")
        .to_string();
    Some((dir, file_name))
}

#[derive(Debug, Clone)]
struct TelemetryConfig {
    otlp_endpoint: String,
    logs_enabled: bool,
    console_enabled: bool,
    file_path: Option<String>,
    service_name: String,
}

fn load_config(default_service_name: &str) -> TelemetryConfig {
    let otlp_endpoint = env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
        .unwrap_or_default()
        .trim()
        .to_string();
    let logs_enabled = logs_export_enabled();
    let console_enabled = parse_bool_env("POLIS_OTEL_CONSOLE");
    let file_path = env::var("POLIS_OTEL_FILE")
        .ok()
        .and_then(|value| normalize_file_path(&value));
    let service_name = resolve_service_name(default_service_name);

    TelemetryConfig {
        otlp_endpoint,
        logs_enabled,
        console_enabled,
        file_path,
        service_name,
    }
}

fn resolve_service_name(default_service_name: &str) -> String {
    env::var("OTEL_SERVICE_NAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default_service_name.to_string())
}

fn telemetry_enabled(otlp_endpoint: &str, console_enabled: bool, file_path: Option<&str>) -> bool {
    !otlp_endpoint.is_empty() || console_enabled || file_path.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn parse_bool_env_accepts_truthy_values() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("POLIS_OTEL_CONSOLE", "1");
        assert!(parse_bool_env("POLIS_OTEL_CONSOLE"));
        std::env::set_var("POLIS_OTEL_CONSOLE", "true");
        assert!(parse_bool_env("POLIS_OTEL_CONSOLE"));
        std::env::set_var("POLIS_OTEL_CONSOLE", "yes");
        assert!(parse_bool_env("POLIS_OTEL_CONSOLE"));
        std::env::set_var("POLIS_OTEL_CONSOLE", "no");
        assert!(!parse_bool_env("POLIS_OTEL_CONSOLE"));
        std::env::remove_var("POLIS_OTEL_CONSOLE");
    }

    #[test]
    fn normalize_file_path_trims_and_rejects_empty() {
        assert_eq!(normalize_file_path(""), None);
        assert_eq!(normalize_file_path("   "), None);
        assert_eq!(
            normalize_file_path("/tmp/trace.jsonl"),
            Some("/tmp/trace.jsonl".to_string())
        );
        assert_eq!(
            normalize_file_path("  ./traces.jsonl "),
            Some("./traces.jsonl".to_string())
        );
    }

    #[test]
    fn resolve_trace_path_builds_dir_and_name() {
        let (dir, file) = resolve_trace_path("/tmp/trace.jsonl").expect("path");
        assert_eq!(dir, PathBuf::from("/tmp"));
        assert_eq!(file, "trace.jsonl");
    }

    #[test]
    fn resolve_trace_path_defaults_parent_for_bare_filename() {
        let (dir, file) = resolve_trace_path("trace.jsonl").expect("path");
        assert_eq!(dir, PathBuf::new());
        assert_eq!(file, "trace.jsonl");
    }

    #[test]
    fn load_config_reads_env_vars() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318");
        std::env::remove_var("OTEL_LOGS_EXPORTER");
        std::env::set_var("POLIS_OTEL_CONSOLE", "true");
        std::env::set_var("POLIS_OTEL_FILE", "./traces.jsonl");
        std::env::set_var("OTEL_SERVICE_NAME", "polis-test");

        let config = load_config("default");
        assert_eq!(config.otlp_endpoint, "http://localhost:4318");
        assert!(config.logs_enabled);
        assert!(config.console_enabled);
        assert_eq!(config.file_path, Some("./traces.jsonl".to_string()));
        assert_eq!(config.service_name, "polis-test");

        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "  http://localhost:4318 \n");
        assert_eq!(
            load_config("default").otlp_endpoint,
            "http://localhost:4318"
        );
        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "   ");
        assert!(load_config("default").otlp_endpoint.is_empty());

        std::env::set_var("OTEL_LOGS_EXPORTER", " NONE ");
        assert!(!load_config("default").logs_enabled);
        std::env::set_var("OTEL_LOGS_EXPORTER", "otlp");
        assert!(load_config("default").logs_enabled);

        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::remove_var("OTEL_LOGS_EXPORTER");
        std::env::remove_var("POLIS_OTEL_CONSOLE");
        std::env::remove_var("POLIS_OTEL_FILE");
        std::env::remove_var("OTEL_SERVICE_NAME");
    }

    #[test]
    fn resolve_service_name_defaults() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("OTEL_SERVICE_NAME");
        let name = resolve_service_name("default-service");
        assert_eq!(name, "default-service");
    }

    #[test]
    fn telemetry_enabled_requires_any_sink() {
        assert!(!telemetry_enabled("", false, None));
        assert!(telemetry_enabled("http://localhost:4318", false, None));
        assert!(telemetry_enabled("", true, None));
        assert!(telemetry_enabled("", false, Some("/tmp/trace.jsonl")));
    }

    #[test]
    fn init_configures_console_and_file_layers() {
        let _guard = ENV_LOCK.lock().expect("env lock");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let file_path = std::env::temp_dir().join(format!("polis-traces-{nanos}.jsonl"));

        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::remove_var("OTEL_LOGS_EXPORTER");
        std::env::set_var("POLIS_OTEL_CONSOLE", "true");
        std::env::set_var("POLIS_OTEL_FILE", file_path.to_string_lossy().to_string());
        std::env::set_var("OTEL_SERVICE_NAME", "polis-telemetry-test");

        init("default-service");

        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::remove_var("POLIS_OTEL_CONSOLE");
        std::env::remove_var("POLIS_OTEL_FILE");
        std::env::remove_var("OTEL_SERVICE_NAME");
    }

    /// Console output is the caller's own, so only a real sink yields layers.
    #[test]
    fn layers_need_an_export_sink() {
        let _guard = ENV_LOCK.lock().expect("env lock");
        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::remove_var("OTEL_LOGS_EXPORTER");
        std::env::remove_var("POLIS_OTEL_FILE");
        std::env::set_var("POLIS_OTEL_CONSOLE", "true");
        assert!(layers::<tracing_subscriber::Registry>("svc").is_none());

        std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:9");
        assert!(layers::<tracing_subscriber::Registry>("svc").is_some());

        std::env::set_var("OTEL_LOGS_EXPORTER", "none");
        assert!(layers::<tracing_subscriber::Registry>("svc").is_some());

        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::remove_var("OTEL_LOGS_EXPORTER");
        std::env::remove_var("POLIS_OTEL_CONSOLE");
    }

    /// A trace file that cannot be written leaves telemetry off rather than
    /// failing startup.
    #[test]
    fn an_unwritable_trace_file_yields_no_layer() {
        let _guard = ENV_LOCK.lock().expect("env lock");
        let name = format!("polis-not-a-dir-{}", std::process::id());
        let not_a_dir = std::env::temp_dir().join(name);
        std::fs::write(&not_a_dir, b"").expect("write placeholder file");
        std::env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
        std::env::set_var("POLIS_OTEL_FILE", not_a_dir.join("traces.jsonl"));

        assert!(layers::<tracing_subscriber::Registry>("svc").is_none());

        std::env::remove_var("POLIS_OTEL_FILE");
        let _ = std::fs::remove_file(&not_a_dir);
    }

    /// A base endpoint has to gain the signal path, or 0.32 exports nowhere.
    #[test]
    fn traces_endpoint_completes_a_base_url() {
        assert_eq!(
            traces_endpoint("http://localhost:4318"),
            "http://localhost:4318/v1/traces"
        );
        assert_eq!(
            traces_endpoint("http://localhost:4318/"),
            "http://localhost:4318/v1/traces"
        );
        // Already complete, including a trailing slash, is left as it is.
        assert_eq!(
            traces_endpoint("http://localhost:4318/v1/traces"),
            "http://localhost:4318/v1/traces"
        );
        assert_eq!(
            traces_endpoint("http://collector.example:4318/v1/traces/"),
            "http://collector.example:4318/v1/traces"
        );
        assert_eq!(
            traces_endpoint("http://collector.example:4318/v1/logs"),
            "http://collector.example:4318/v1/traces"
        );
    }

    #[test]
    fn logs_endpoint_completes_a_base_url() {
        assert_eq!(
            logs_endpoint("http://localhost:4318"),
            "http://localhost:4318/v1/logs"
        );
        assert_eq!(
            logs_endpoint("http://localhost:4318/"),
            "http://localhost:4318/v1/logs"
        );
        assert_eq!(
            logs_endpoint("http://localhost:4318/v1/logs"),
            "http://localhost:4318/v1/logs"
        );
        assert_eq!(
            logs_endpoint("http://collector.example:4318/v1/logs/"),
            "http://collector.example:4318/v1/logs"
        );
        assert_eq!(
            logs_endpoint("http://localhost:4318/v1/traces"),
            "http://localhost:4318/v1/logs"
        );
        assert_eq!(
            logs_endpoint("http://collector.example:4318/v1/traces/"),
            "http://collector.example:4318/v1/logs"
        );
    }

    #[test]
    fn exporter_target_filter_matches_otlp_and_http_crates_only() {
        for suppressed in [
            "opentelemetry",
            "opentelemetry::global",
            "opentelemetry_sdk",
            "opentelemetry_sdk::logs",
            "opentelemetry-otlp",
            "opentelemetry-http",
            "opentelemetry-appender-tracing",
            "reqwest",
            "reqwest::connect",
            "hyper",
            "hyper::proto::h1",
            "hyper_util::client::legacy",
            "hyper_rustls",
            "h2",
            "h2::codec",
            "rustls::client",
            "rustls_platform_verifier",
            "tonic::transport",
            "tower::buffer",
            "tower_http::trace",
        ] {
            assert!(
                is_exporter_target(suppressed),
                "expected {suppressed} to be filtered out"
            );
        }

        for allowed in [
            "polis_telemetry",
            "polisctl",
            "agentbridge",
            "agentbridge_cli::commands::register",
            "opentelemetryfoo",
            "hyperdrive",
            "reqwest_consumer",
            "h2_app",
        ] {
            assert!(
                !is_exporter_target(allowed),
                "expected {allowed} to pass through"
            );
        }
    }

    fn test_resource() -> Resource {
        Resource::builder()
            .with_attributes([KeyValue::new("service.name", "coverage-test")])
            .build()
    }

    /// Building the provider must not need a collector: the exporter only
    /// starts talking to one when spans are exported.
    #[test]
    fn build_provider_succeeds_without_a_collector() {
        let provider = build_provider("http://127.0.0.1:9/", test_resource())
            .expect("provider builds offline");
        let _ = provider.shutdown();
    }

    /// A base endpoint is completed on the way into the exporter, so the same
    /// value that worked before the 0.32 move still works.
    #[test]
    fn build_provider_accepts_a_base_endpoint() {
        let provider =
            build_provider("http://127.0.0.1:9", test_resource()).expect("provider builds");
        let _ = provider.shutdown();
    }

    #[test]
    fn build_logger_provider_succeeds_without_a_collector() {
        let provider = build_logger_provider("http://127.0.0.1:9/", test_resource())
            .expect("logger provider builds offline");
        let _ = provider.shutdown();
    }

    #[test]
    fn build_logger_provider_accepts_a_base_endpoint() {
        let provider = build_logger_provider("http://127.0.0.1:9", test_resource())
            .expect("logger provider builds");
        let _ = provider.shutdown();
    }

    #[test]
    fn build_logger_provider_rejects_malformed_endpoint_cleanly() {
        assert!(build_logger_provider("http://[::1", test_resource()).is_none());
    }

    /// Shutting down before anything was initialised must be a no-op, since
    /// shadictl calls it unconditionally on the way out.
    #[test]
    fn shutdown_without_init_is_harmless() {
        shutdown();
    }
}
