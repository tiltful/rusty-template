//! OpenAPI 3.1 specification and Scalar API reference.

use axum::{response::Html, routing::get, Json, Router};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use utoipa_scalar::Scalar;

#[derive(Debug, Serialize, ToSchema)]
struct HealthResponse {
    status: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct VersionResponse {
    name: String,
    version: String,
}

#[utoipa::path(
    get,
    path = "/health",
    responses((status = 200, description = "Service health", body = HealthResponse))
)]
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".to_owned() })
}

#[utoipa::path(
    get,
    path = "/version",
    responses((status = 200, description = "Application version", body = VersionResponse))
)]
async fn version() -> Json<VersionResponse> {
    Json(VersionResponse {
        name: env!("CARGO_PKG_NAME").to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

fn documented_routes() -> (Router, utoipa::openapi::OpenApi) {
    OpenApiRouter::new()
        .routes(routes!(health))
        .routes(routes!(version))
        .split_for_parts()
}

/// Adds health/version endpoints, the OpenAPI JSON document and Scalar UI.
pub fn router() -> Router {
    let (router, openapi) = documented_routes();
    let scalar_html = Scalar::new(openapi.clone())
        .title("API Reference")
        .to_html();

    router
        .route(
            "/openapi.json",
            get(move || {
                let openapi = openapi.clone();
                async move { Json(openapi) }
            }),
        )
        .route(
            "/docs",
            get(move || {
                let html = scalar_html.clone();
                async move { Html(html) }
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::documented_routes;

    #[test]
    fn openapi_contains_health_and_version_endpoints() {
        let (_, openapi) = documented_routes();
        let paths = openapi.paths.paths;
        assert!(paths.contains_key("/health"));
        assert!(paths.contains_key("/version"));
    }
}
