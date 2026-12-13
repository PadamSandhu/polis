# Telemetry

`agntcy-polis-telemetry` is the OpenTelemetry setup every POLIS consumer
shares. It is opt-in: with no exporter and no console flag configured, it is a
no-op and nothing touches the network.

## What it installs

Two entry points, either called once per process:

- **`init(service_name)`** — builds a complete subscriber: console output,
  OTLP export when configured, and a JSON trace file when configured.
- **`layers(service_name)`** — for a binary that builds its own subscriber and
  wants only the export layers. Returns `None` when neither OTLP nor a trace
  file is configured.

Export is batched on its own thread, so ending a span never blocks inside an
async reactor. Because it is batched, queued spans are lost if the process
simply exits — call **`shutdown()`** on the way out to flush and stop the
exporter.

## Environment variables

| Variable | Effect |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | OTLP/HTTP base endpoint, e.g. `http://localhost:4318` |
| `OTEL_SERVICE_NAME` | Overrides the reported service name |
| `POLIS_OTEL_CONSOLE` | Set to `1`, `true` or `yes` to print spans to stdout. It works alongside OTLP export |
| `POLIS_OTEL_FILE` | Write JSON trace records to a file, one object per line |

`OTEL_EXPORTER_OTLP_ENDPOINT` is a base URL per the OpenTelemetry spec; the
signal path is completed internally, so a bare base endpoint works.

## A local collector

```yaml
receivers:
  otlp:
    protocols:
      http:

exporters:
  logging:

service:
  pipelines:
    traces:
      receivers: [otlp]
      exporters: [logging]
```

```bash
otelcol --config otelcol.yaml
export OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318
```

Any process that calls `init` then exports to it.

## Consumers

The crate is shared, so spans from different products correlate: service
naming is standardised under the `service.namespace=polis` resource
attribute. shadi documents its own `trace`
command for reading a local trace file, and
[agentbridge](https://github.com/a2aproject/agentbridge) documents how its
listeners export.

## Next steps

- [Library Guide](api_integration.md) — wiring the crate into a binary.
- [Architecture](architecture.md) — where telemetry sits.
