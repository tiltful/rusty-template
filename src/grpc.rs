//! Tonic gRPC transport and service implementation.

/// Generated Protocol Buffer messages and gRPC service definitions.
#[allow(missing_docs)]
pub mod proto {
    tonic::include_proto!("greeting.v1");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tonic::Request;

    #[tokio::test]
    async fn say_hello_uses_the_supplied_name() {
        let response = Greeting
            .say_hello(Request::new(SayHelloRequest {
                name: "Tilt".to_owned(),
            }))
            .await
            .expect("greeting should succeed")
            .into_inner();

        let encoded = prost::Message::encode_to_vec(&response);
        let decoded = <SayHelloResponse as prost::Message>::decode(encoded.as_slice())
            .expect("greeting response should decode");

        assert_eq!(decoded, response);
        assert_eq!(response.message, "Hello, Tilt!");
    }

    #[tokio::test]
    async fn say_hello_defaults_to_world_for_blank_names() {
        let response = Greeting
            .say_hello(Request::new(SayHelloRequest {
                name: "  ".to_owned(),
            }))
            .await
            .expect("greeting should succeed");

        assert_eq!(response.into_inner().message, "Hello, world!");
    }
}

use proto::{
    greeting_service_server::{GreetingService, GreetingServiceServer},
    SayHelloRequest, SayHelloResponse,
};
use tonic::{Request, Response, Status};
use tonic_prost as _;
{% unless use_axum or use_graphql or use_api_docs %}
use tonic::transport::Server;
{% endunless %}

#[derive(Debug, Default)]
struct Greeting;

#[tonic::async_trait]
impl GreetingService for Greeting {
    {% if use_tracing or use_observability %}
    #[tracing::instrument(skip(self, request))]
    {% endif %}
    async fn say_hello(
        &self,
        request: Request<SayHelloRequest>,
    ) -> Result<Response<SayHelloResponse>, Status> {
        {% if use_observability %}
        crate::observability::record_grpc_request();
        {% endif %}
        let name = request.into_inner().name;
        let name = if name.trim().is_empty() { "world" } else { name.trim() };
        Ok(Response::new(SayHelloResponse {
            message: format!("Hello, {name}!"),
        }))
    }
}

{% if use_axum or use_graphql or use_api_docs %}
/// Merges the gRPC services into the existing Axum router.
///
/// HTTP and gRPC then share the same TCP listener. Axum handles HTTP routes,
/// while Tonic dispatches requests by their gRPC service path.
pub async fn merge_into(app: axum::Router) -> anyhow::Result<axum::Router> {
    let (health_reporter, health_service) = tonic_health::server::health_reporter();
    health_reporter
        .set_serving::<GreetingServiceServer<Greeting>>()
        .await;

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(tonic::include_file_descriptor_set!(
            "greeting_descriptor"
        ))
        .register_encoded_file_descriptor_set(tonic_health::pb::FILE_DESCRIPTOR_SET)
        .build_v1()?;

    Ok(tonic::service::Routes::from(app)
        .add_service(health_service)
        .add_service(reflection)
        .add_service(GreetingServiceServer::new(Greeting))
        .prepare()
        .into_axum_router())
}
{% endif %}

{% unless use_axum or use_graphql or use_api_docs %}
/// Runs the gRPC server with health checking and server reflection.
pub async fn serve(port: u16) -> anyhow::Result<()> {
    let addr = ([0, 0, 0, 0], port).into();
    let (health_reporter, health_service) = tonic_health::server::health_reporter();
    health_reporter
        .set_serving::<GreetingServiceServer<Greeting>>()
        .await;

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(tonic::include_file_descriptor_set!(
            "greeting_descriptor"
        ))
        .register_encoded_file_descriptor_set(tonic_health::pb::FILE_DESCRIPTOR_SET)
        .build_v1()?;

    Server::builder()
        .add_service(health_service)
        .add_service(reflection)
        .add_service(GreetingServiceServer::new(Greeting))
        .serve_with_shutdown(addr, async {
            #[cfg(unix)]
            {
                let mut terminate = tokio::signal::unix::signal(
                    tokio::signal::unix::SignalKind::terminate(),
                )
                .expect("install SIGTERM handler");
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {},
                    _ = terminate.recv() => {},
                }
            }
            #[cfg(not(unix))]
            tokio::signal::ctrl_c().await.expect("listen for Ctrl+C");
        })
        .await?;
    Ok(())
}
{% endunless %}
