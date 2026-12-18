//! GraphQL API, GraphiQL IDE and WebSocket subscriptions.

use std::time::Duration;

use async_graphql::{http::GraphiQLSource, Object, Schema, Subscription};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse, GraphQLSubscription};
use axum::{extract::State, response::Html, routing::get, Router};
use futures_util::{stream, Stream};

/// The executable GraphQL schema shared by HTTP and WebSocket handlers.
pub type AppSchema = Schema<QueryRoot, MutationRoot, SubscriptionRoot>;

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    /// Returns a greeting for the supplied name.
    async fn hello(&self, name: Option<String>) -> String {
        let name = name.as_deref().filter(|value| !value.trim().is_empty()).unwrap_or("world");
        format!("Hello, {}!", name.trim())
    }

    /// Returns the service health status.
    async fn health(&self) -> &'static str {
        "ok"
    }
}

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    /// Echoes a message. Replace this example with application mutations.
    async fn echo(&self, message: String) -> String {
        message
    }
}

pub struct SubscriptionRoot;

#[Subscription]
impl SubscriptionRoot {
    /// Emits an incrementing counter every second until the client disconnects.
    async fn ticks(&self) -> impl Stream<Item = i64> {
        stream::unfold(
            (tokio::time::interval(Duration::from_secs(1)), 0_i64),
            |(mut interval, tick)| async move {
                interval.tick().await;
                Some((tick, (interval, tick + 1)))
            },
        )
    }
}

fn schema() -> AppSchema {
    Schema::build(QueryRoot, MutationRoot, SubscriptionRoot)
        .limit_depth(8)
        .limit_complexity(256)
        .finish()
}

async fn graphiql() -> Html<String> {
    Html(
        GraphiQLSource::build()
            .endpoint("/graphql")
            .subscription_endpoint("/graphql/ws")
            .finish(),
    )
}

async fn graphql_handler(
    State(schema): State<AppSchema>,
    request: GraphQLRequest,
) -> GraphQLResponse {
    schema.execute(request.into_inner()).await.into()
}

/// Adds the GraphQL HTTP endpoint, GraphiQL and WebSocket subscription service.
pub fn router() -> Router {
    let schema = schema();
    Router::new()
        .route("/graphql", axum::routing::post(graphql_handler))
        .route("/graphiql", get(graphiql))
        .route_service("/graphql/ws", GraphQLSubscription::new(schema.clone()))
        .with_state(schema)
}

#[cfg(test)]
mod tests {
    use async_graphql::value;
    use futures_util::StreamExt;

    use super::schema;

    #[tokio::test]
    async fn query_returns_a_greeting() {
        let response = schema().execute(r#"{ hello(name: "Tilt") health }"#).await;
        assert!(response.errors.is_empty(), "unexpected GraphQL errors: {:?}", response.errors);
        assert_eq!(response.data, value!({"hello": "Hello, Tilt!", "health": "ok"}));
    }

    #[tokio::test]
    async fn subscription_emits_values() {
        let mut stream = schema().execute_stream("subscription { ticks }");
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            stream.next(),
        )
        .await
        .expect("subscription should emit within two seconds")
        .expect("subscription should remain open");

        assert!(response.errors.is_empty());
        assert_eq!(response.data, value!({"ticks": 0}));
    }
}
