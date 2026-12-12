use super::*;
use crate::error::SpectraBridgeError;

/// A request with no endpoint to ask is missing configuration, which the
/// caller mends by adding one: a front end words it as a refusal and offers
/// no retry. An endpoint that does not answer is the network's failure.
#[test]
fn no_endpoint_is_refused_and_a_provider_failure_is_not() {
    match SpectraBridgeError::from(ApiError::NoEndpoint) {
        SpectraBridgeError::InvalidInput { reason } => {
            assert_eq!(
                reason.template,
                "No endpoint serves this request. Add one for this network."
            );
            assert!(reason.args.is_empty());
        }
        other => panic!("no endpoint read as {other:?}"),
    }
    for failure in [
        ApiError::Transport("operation timed out".into()),
        ApiError::Status {
            status: 503,
            body: "unavailable".into(),
        },
    ] {
        assert!(
            matches!(
                SpectraBridgeError::from(failure.clone()),
                SpectraBridgeError::Network { .. }
            ),
            "{failure:?}"
        );
    }
}
