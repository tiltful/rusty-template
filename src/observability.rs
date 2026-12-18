//! OpenTelemetry exporters wired into the application's tracing subscriber.

use opentelemetry::trace::TracerProvider;
{% if use_axum or use_grpc %}
use opentelemetry::metrics::Counter;
use std::sync::OnceLock;
{% endif %}
use opentelemetry_otlp::{MetricExporter, SpanExporter};
use opentelemetry_sdk::{metrics::SdkMeterProvider, trace::SdkTracerProvider, Resource};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Keeps telemetry providers alive until the application shuts down.
pub struct Telemetry {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        if let Err(error) = self.tracer_provider.shutdown() {
            eprintln!("failed to shut down trace provider: {error}");
        }
        if let Err(error) = self.meter_provider.shutdown() {
            eprintln!("failed to shut down meter provider: {error}");
        }
    }
}

{% if use_axum %}
static HTTP_REQUESTS: OnceLock<Counter<u64>> = OnceLock::new();

/// Records an HTTP request in the OpenTelemetry metrics pipeline.
pub fn record_http_request() {
    HTTP_REQUESTS
        .get_or_init(|| {
            opentelemetry::global::meter(env!("CARGO_PKG_NAME"))
                .u64_counter("http.server.requests")
                .build()
        })
        .add(1, &[]);
}
{% endif %}
{% if use_grpc %}
static GRPC_REQUESTS: OnceLock<Counter<u64>> = OnceLock::new();

/// Records a gRPC request in the OpenTelemetry metrics pipeline.
pub fn record_grpc_request() {
    GRPC_REQUESTS
        .get_or_init(|| {
            opentelemetry::global::meter(env!("CARGO_PKG_NAME"))
                .u64_counter("grpc.server.requests")
                .build()
        })
        .add(1, &[]);
}
{% endif %}

/// Initializes OTLP trace and metric exporters and connects tracing spans to OpenTelemetry.
pub fn init() -> anyhow::Result<Telemetry> {
    let service_name = std::env::var("OTEL_SERVICE_NAME")
        .unwrap_or_else(|_| env!("CARGO_PKG_NAME").to_owned());
    let resource = Resource::builder().with_service_name(service_name).build();

    let span_exporter = SpanExporter::builder().with_tonic().build()?;
    let tracer_provider = SdkTracerProvider::builder()
        .with_resource(resource.clone())
        .with_batch_exporter(span_exporter)
        .build();

    let metric_exporter = MetricExporter::builder().with_tonic().build()?;
    let meter_provider = SdkMeterProvider::builder()
        .with_resource(resource)
        .with_periodic_exporter(metric_exporter)
        .build();
    opentelemetry::global::set_meter_provider(meter_provider.clone());

    let tracer = tracer_provider.tracer(env!("CARGO_PKG_NAME"));
    let telemetry_layer = tracing_opentelemetry::layer().with_tracer(tracer);
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_error::ErrorLayer::default())
        .with(tracing_subscriber::fmt::layer().json())
        .with(telemetry_layer)
        .try_init()?;
    tracing::info!("OpenTelemetry exporters initialized");

    Ok(Telemetry {
        tracer_provider,
        meter_provider,
    })
}
