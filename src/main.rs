{% if crate_type == "bin" %}
//! # {{project-name}}
//! {{description}}

#![forbid(unsafe_code)]

{% if architecture == "modular" and use_graphql == false and use_api_docs == false %}
mod app;
mod presentation;
mod state;
{% elsif architecture == "ddd" and use_graphql == false and use_api_docs == false %}
mod application;
mod domain;
mod infrastructure;
mod presentation;
mod state;
{% endif %}
{% if use_grpc %}
mod grpc;
{% endif %}
{% if use_graphql %}
mod graphql;
{% endif %}
{% if use_api_docs %}
mod api_docs;
{% endif %}
{% if use_observability %}
mod observability;
{% endif %}

{% if use_tracing and use_observability == false %}
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

fn init_tracing() {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_error::ErrorLayer::default())
        .with(tracing_subscriber::fmt::layer().json())
        .init();
}
{% endif %}
{% if use_config or use_observability %}
fn load_dotenv() -> anyhow::Result<()> {
    if std::path::Path::new(".env").is_file() {
        dotenvy::dotenv()?;
    }
    Ok(())
}
{% endif %}
{% if use_config %}
#[derive(Debug, serde::Deserialize)]
#[serde(default)]
struct Settings {
    port: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self { port: 3000 }
    }
}

fn load_settings() -> anyhow::Result<Settings> {
    Ok(config::Config::builder()
        .add_source(config::File::with_name("config").required(false))
        .add_source(config::Environment::with_prefix("APP").prefix_separator("_").separator("__").try_parsing(true))
        .build()?
        .try_deserialize()?)
}


{% endif %}
{% if use_config or use_sqlx or use_redis or use_reqwest %}
fn init_integrations() -> anyhow::Result<{% if use_config %}Settings{% else %}(){% endif %}> {
    {% if use_config %}
    let settings = load_settings()?;
    {% endif %}
    {% if use_sqlx %}
    // Configure the pool here and connect once DATABASE_URL is available.
    let _database_pool_options = sqlx::postgres::PgPoolOptions::new();
    let _now = time::OffsetDateTime::now_utc();
    let _request_id = uuid::Uuid::now_v7();
    {% endif %}
    {% if use_redis %}
    let redis_url = std::env::var("REDIS_URL")
        .unwrap_or_else(|_| "redis://127.0.0.1/".to_owned());
    let _redis_client = redis::Client::open(redis_url)?;
    {% endif %}
    {% if use_reqwest %}
    let _http_client = reqwest::Client::builder().build()?;
    {% endif %}
    {% if use_config %}
    Ok(settings)
    {% else %}
    Ok(())
    {% endif %}
}
{% endif %}
{% if use_axum or use_graphql or use_api_docs %}
{% if architecture == "minimal" or use_graphql or use_api_docs %}
use axum::{routing::get, Router};
{% else %}
use axum::{extract::State, routing::get, Router};
{% endif %}
use tower_http::compression::CompressionLayer;
{% if use_tracing or use_observability %}
use tower_http::trace::TraceLayer;
{% endif %}

{% if use_graphql or use_api_docs %}
fn index_html() -> &'static str {
    r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <title>{{project-name}} API</title>
  <style>
    :root { font-family: ui-sans-serif, system-ui, sans-serif; color: #e8edf5; background: #101722; }
    body { max-width: 760px; margin: 12vh auto; padding: 0 24px; }
    h1 { font-size: clamp(2rem, 6vw, 3.5rem); margin-bottom: .4rem; }
    p { color: #a9b5c7; line-height: 1.6; }
    nav { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 2rem; }
    a { color: #9dc5ff; border: 1px solid #34445a; border-radius: 10px; padding: 12px 16px; text-decoration: none; }
    a:hover { background: #1d2b3d; }
  </style>
</head>
<body>
  <h1>{{project-name}}</h1>
  <p>{{description}}</p>
  <p>Service is running. Explore the available interfaces:</p>
  <nav>
    {% if use_api_docs %}<a href="/docs">REST API reference</a><a href="/openapi.json">OpenAPI JSON</a><a href="/health">Health</a><a href="/version">Version</a>{% endif %}
    {% if use_graphql %}<a href="/graphiql">GraphiQL IDE</a><a href="/graphql">GraphQL endpoint</a>{% endif %}
  </nav>
</body>
</html>"#
}
{% endif %}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate = match tokio::signal::unix::signal(
            tokio::signal::unix::SignalKind::terminate(),
        ) {
            Ok(signal) => signal,
            Err(error) => {
                eprintln!("failed to install SIGTERM handler: {error}; waiting for Ctrl+C instead");
                if let Err(error) = tokio::signal::ctrl_c().await {
                    eprintln!("failed to listen for Ctrl+C: {error}");
                }
                return;
            }
        };

        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    eprintln!("failed to listen for Ctrl+C: {error}");
                }
            }
            _ = terminate.recv() => {}
        }
    }

    #[cfg(not(unix))]
    {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("failed to listen for Ctrl+C: {error}");
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    {% if use_config or use_observability %}
    load_dotenv()?;
    {% endif %}
    {% if use_observability %}
    let _telemetry = observability::init()?;
    tracing::info!("OpenTelemetry initialized");
    {% elsif use_tracing %}
    init_tracing();
    {% endif %}
    {% if use_config %}
    {% if use_axum or use_graphql or use_api_docs %}
    let settings = init_integrations()?;
    {% else %}
    let _settings = init_integrations()?;
    {% endif %}
    {% elsif use_sqlx or use_redis or use_reqwest %}
    init_integrations()?;
    {% endif %}

{% if architecture == "minimal" or use_graphql or use_api_docs %}
    let app = Router::new()
        .route("/", get(|| async { {% if use_observability %}observability::record_http_request(); {% endif %}{% if use_graphql or use_api_docs %}index_html(){% else %}"Hello, world!"{% endif %} }))
        .layer(CompressionLayer::new());
{% else %}
    let state = state::AppState::default();
    let app = Router::new()
        .route(
            "/",
            get(|State(state): State<state::AppState>| async move {
                {% if use_observability %}observability::record_http_request();{% endif %}
                {% if use_graphql or use_api_docs %}let _ = state; index_html(){% else %}presentation::greeting(&state){% endif %}
            }),
        )
        .with_state(state)
        .layer(CompressionLayer::new());
{% endif %}
    {% if use_graphql %}
    let app = app.merge(graphql::router());
    {% endif %}
    {% if use_api_docs %}
    let app = app.merge(api_docs::router());
    {% endif %}
    {% if use_tracing or use_observability %}
    let app = app.layer(TraceLayer::new_for_http());
    {% endif %}
    {% if use_config %}
    let port = settings.port;
    {% else %}
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "3000".to_owned())
        .parse::<u16>()?;
    {% endif %}
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    {% if use_tracing %}
    {% if use_grpc %}
    tracing::info!("HTTP/gRPC server listening on {}", listener.local_addr()?);
    {% else %}
    tracing::info!("HTTP server listening on {}", listener.local_addr()?);
    {% endif %}
    {% endif %}
    {% if use_grpc %}
    let app = grpc::merge_into(app).await?;
    {% endif %}
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}
{% elsif use_tokio or use_sqlx or use_redis or use_reqwest or use_grpc or use_observability %}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    {% if use_config or use_observability %}
    load_dotenv()?;
    {% endif %}
    {% if use_observability %}
    let _telemetry = observability::init()?;
    {% elsif use_tracing %}
    init_tracing();
    tracing::info!("Application started");
    {% endif %}
    {% if use_config %}
    let settings = init_integrations()?;
    {% elsif use_sqlx or use_redis or use_reqwest %}
    init_integrations()?;
    {% endif %}
    {% if architecture != "minimal" %}
    run_architecture();
    {% endif %}
    {% if use_grpc %}
    {% if use_config %}
    let port = settings.port;
    {% else %}
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "3000".to_owned())
        .parse::<u16>()?;
    {% endif %}
    grpc::serve(port).await?;
    {% endif %}
    Ok(())
}
{% else %}
{% if use_config %}
fn main() -> anyhow::Result<()> {
    {% if use_config or use_observability %}
    load_dotenv()?;
    {% endif %}
    {% if use_tracing %}
    init_tracing();
    {% endif %}
    init_integrations()?;
    {% if architecture != "minimal" %}
    run_architecture();
    {% elsif use_tracing %}
    tracing::info!("Application started");
    {% else %}
    println!("Hello from {{project-name}}!");
    {% endif %}
    Ok(())
}
{% else %}
fn main() {
    {% if use_config or use_observability %}
    load_dotenv().expect("failed to load .env");
    {% endif %}
    {% if architecture != "minimal" %}
    run_architecture();
    {% elsif use_tracing %}
    init_tracing();
    tracing::info!("Application started");
    {% else %}
    println!("Hello from {{project-name}}!");
    {% endif %}
}
{% endif %}
{% endif %}
{% endif %}

{% if architecture == "modular" and use_axum == false and use_graphql == false and use_api_docs == false %}
fn run_architecture() {
    let state = state::AppState::default();
    println!("{}", presentation::greeting(&state));
}
{% elsif architecture == "ddd" and use_axum == false and use_graphql == false and use_api_docs == false %}
fn run_architecture() {
    let state = state::AppState::default();
    println!("{}", presentation::greeting(&state));
}
{% endif %}

{% if use_config %}
#[cfg(test)]
mod settings_tests {
    use super::{load_settings, Settings};

    #[test]
    fn missing_configuration_uses_default_port() -> Result<(), Box<dyn std::error::Error>> {
        let settings = config::Config::builder()
            .build()?
            .try_deserialize::<Settings>()?;

        assert_eq!(settings.port, 3000);
        Ok(())
    }

    #[test]
    fn configured_port_is_deserialized() -> Result<(), Box<dyn std::error::Error>> {
        let settings = config::Config::builder()
            .set_override("port", 8080)?
            .build()?
            .try_deserialize::<Settings>()?;

        assert_eq!(settings.port, 8080);
        Ok(())
    }

    #[test]
    fn config_file_is_loaded() -> Result<(), Box<dyn std::error::Error>> {
        let settings = config::Config::builder()
            .add_source(config::File::with_name("config"))
            .build()?
            .try_deserialize::<Settings>()?;

        assert_eq!(settings.port, 3000);
        Ok(())
    }

    #[test]
    fn process_environment_overrides_file_configuration() -> Result<(), Box<dyn std::error::Error>> {
        let Ok(expected_port) = std::env::var("APP_PORT") else {
            return Ok(());
        };
        let settings = load_settings()?;

        assert_eq!(settings.port, expected_port.parse::<u16>()?);
        Ok(())
    }

    #[test]
    fn invalid_port_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        let result = config::Config::builder()
            .set_override("port", "70000")?
            .build()?
            .try_deserialize::<Settings>();

        assert!(result.is_err());
        Ok(())
    }
}
{% endif %}
