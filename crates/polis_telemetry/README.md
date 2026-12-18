# polis_telemetry

OpenTelemetry setup and tracing sinks for runtimes and command-line tools.

Three entry points: `init` for a binary that owns its subscriber, `layers` for
one that composes its own, and `shutdown` to flush the exporters before exit.

When `OTEL_EXPORTER_OTLP_ENDPOINT` is set, spans export to `/v1/traces` and
`tracing` events export to `/v1/logs` as OTLP log records (carrying the active
span's trace and span IDs when emitted inside a span).

## Configuration

| Variable | Effect |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Send spans and log records to an OTLP collector |
| `OTEL_LOGS_EXPORTER` | Set to `none` to turn off OTLP log export and keep traces only |
| `OTEL_SERVICE_NAME` | Override the service name passed in by the caller |
| `POLIS_OTEL_CONSOLE` | Also write spans and events to the console |
| `POLIS_OTEL_FILE` | Also write spans and events to a file |

With none of them set, tracing is inert.
