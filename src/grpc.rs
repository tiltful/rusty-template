//! Tonic gRPC transport and service implementation.

pub mod proto {
    tonic::include_proto!("greeting.v1");
}

use proto::{
    greeting_service_server::{GreetingService, GreetingServiceServer},
    SayHelloRequest, SayHelloResponse,
};
use tonic::{transport::Server, Request, Response, Status};

#[derive(Debug, Default)]
struct Greeting;

#[tonic::async_trait]
impl GreetingService for Greeting {
    async fn say_hello(
        &self,
        request: Request<SayHelloRequest>,
    ) -> Result<Response<SayHelloResponse>, Status> {
        let name = request.into_inner().name;
        let name = if name.trim().is_empty() { "world" } else { name.trim() };
        Ok(Response::new(SayHelloResponse {
            message: format!("Hello, {name}!"),
        }))
    }
}

/// Runs the gRPC server with health checking and server reflection.
pub async fn serve(port: u16) -> anyhow::Result<()> {
    let addr = ([0, 0, 0, 0], port).into();
    let (mut health_reporter, health_service) = tonic_health::server::health_reporter();
    health_reporter
        .set_serving::<GreetingServiceServer<Greeting>>()
        .await;

    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(tonic::include_file_descriptor_set!(
            "greeting_descriptor"
        ))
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
