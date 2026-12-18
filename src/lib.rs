{% if crate_type == "lib" %}
//! # {{project-name}}
//! {{description}}

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Returns a friendly greeting.
///
/// # Examples
///
/// ```
/// assert_eq!({{crate_name}}::greeting(), "Hello, world!");
/// ```
pub fn greeting() -> &'static str {
    "Hello, world!"
}

{% if use_grpc %}
/// Tonic gRPC transport and generated Protocol Buffer types.
pub mod grpc;
{% endif %}
{% if use_observability %}
/// OpenTelemetry initialization and metrics helpers.
pub mod observability;
{% endif %}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_is_available() {
        assert_eq!(greeting(), "Hello, world!");
    }
}
{% endif %}
