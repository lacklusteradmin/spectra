//! Shared wire handling; chain clients still own methods and domain decoding.
use std::sync::Arc;

use crate::api::endpoint::EndpointApi;
use crate::api::error::{ApiError, OrDecode};
use crate::api::http::{HttpClient, RetryProfile, race};
use serde_json::{Value, json};

pub(crate) async fn call(
    api: EndpointApi,
    client: &Arc<HttpClient>,
    endpoints: &[String],
    method: &str,
    params: Value,
) -> Result<Value, ApiError> {
    let body = match api {
        EndpointApi::XrplJsonRpc => json!({"method": method, "params": [params]}),
        EndpointApi::NearJsonRpc => {
            json!({"jsonrpc": "2.0", "id": "1", "method": method, "params": params})
        }
        EndpointApi::EvmJsonRpc
        | EndpointApi::SolanaJsonRpc
        | EndpointApi::SubstrateJsonRpc
        | EndpointApi::LotusJsonRpc => {
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
        }
        _ => {
            return Err(ApiError::InvalidInput(format!(
                "{} is not a JSON-RPC API",
                api.as_str()
            )));
        }
    };
    let body = Arc::new(body);
    race(endpoints, |url| {
        let client = Arc::clone(client);
        let body = Arc::clone(&body);
        async move {
            let response: Value = client
                .post_json(&url, &*body, RetryProfile::ChainRead)
                .await?;
            decode(api, response)
        }
    })
    .await
}

fn decode(api: EndpointApi, response: Value) -> Result<Value, ApiError> {
    if let Some(error) = response.get("error").filter(|error| !error.is_null()) {
        return Err(ApiError::Rejected(format!(
            "{} rpc error: {error}",
            api.as_str()
        )));
    }
    let result = response
        .get("result")
        .ok_or_else(|| ApiError::Decode(format!("{}: missing result", api.as_str())))?;
    if api == EndpointApi::XrplJsonRpc
        && result.get("status").and_then(Value::as_str) == Some("error")
    {
        return Err(ApiError::Rejected(format!(
            "xrp rpc error: {}",
            result
                .get("error_message")
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
        )));
    }
    Ok(result.clone())
}

/// Bytes as the EVM and Substrate JSON-RPC, and VeChainThor's REST API,
/// write them: hex behind `0x`. Hex without the prefix is not their answer.
pub(crate) fn decode_hex(text: &str) -> Result<Vec<u8>, ApiError> {
    Ok(hex::decode(
        text.strip_prefix("0x")
            .or_decode("hex: missing 0x prefix")?,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, method},
    };

    #[test]
    fn hex_is_read_only_behind_its_prefix() {
        assert_eq!(decode_hex("0x00ff").unwrap(), [0x00, 0xff]);
        assert_eq!(decode_hex("0x").unwrap(), [] as [u8; 0]);
        for bad in ["00ff", "0x0", "0xzz", "0X00ff", ""] {
            assert!(matches!(decode_hex(bad), Err(ApiError::Decode(_))), "{bad}");
        }
    }

    #[tokio::test]
    async fn retries_protocol_errors_and_preserves_rpc_dialects() {
        for (api, request) in [
            (
                EndpointApi::EvmJsonRpc,
                json!({"jsonrpc":"2.0","id":1,"method":"probe","params":{}}),
            ),
            (
                EndpointApi::NearJsonRpc,
                json!({"jsonrpc":"2.0","id":"1","method":"probe","params":{}}),
            ),
            (
                EndpointApi::XrplJsonRpc,
                json!({"method":"probe","params":[{}]}),
            ),
        ] {
            let bad = MockServer::start().await;
            let good = MockServer::start().await;
            Mock::given(method("POST"))
                .and(body_json(&request))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"error":{"code":-1}})),
                )
                .expect(1)
                .mount(&bad)
                .await;
            Mock::given(method("POST"))
                .and(body_json(&request))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"result":{"value":42},"error":null})),
                )
                .expect(1)
                .mount(&good)
                .await;
            assert_eq!(
                call(
                    api,
                    &HttpClient::shared(),
                    &[bad.uri(), good.uri()],
                    "probe",
                    json!({})
                )
                .await
                .unwrap(),
                json!({"value":42})
            );
        }
    }

    #[test]
    fn malformed_and_xrpl_error_responses_are_not_successes() {
        assert!(decode(EndpointApi::EvmJsonRpc, json!({})).is_err());
        assert!(
            decode(
                EndpointApi::XrplJsonRpc,
                json!({"result":{"status":"error","error_message":"refused"}})
            )
            .unwrap_err()
            .to_string()
            .contains("refused")
        );
    }
}
