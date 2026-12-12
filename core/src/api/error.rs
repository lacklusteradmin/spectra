//! What can go wrong asking a chain service, by who is at fault.

/// A request to a chain service that did not produce a usable answer.
///
/// The variant says what a caller can do about it: `Transport` and `Status`
/// may succeed on another endpoint or later, `Decode` means the service is not
/// speaking the contract this adapter implements, `Rejected` is the service's
/// considered answer, `WrongNetwork` is an endpoint that named another
/// network than the one it is configured for, and `NoEndpoint` and
/// `InvalidInput` never left the device.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiError {
    /// No answer: connection, TLS, proxy, timeout, the kill switch, or every
    /// retry spent on 429 and 5xx.
    #[error("{0}")]
    Transport(String),
    /// The service answered with a non-success status.
    #[error("HTTP {status}: {body}")]
    Status { status: u16, body: String },
    /// The answer did not have the shape this adapter expects.
    #[error("{0}")]
    Decode(String),
    /// The service understood the request and refused it: an RPC error
    /// object, a rejected broadcast, an unknown account.
    #[error("{0}")]
    Rejected(String),
    /// The endpoint answered its network check as another network.
    #[error("{0}")]
    WrongNetwork(String),
    /// Nothing to ask: no endpoint serves this request. Missing
    /// configuration, which adding an endpoint mends, and no provider's
    /// failure.
    #[error("No endpoint serves this request. Add one for this network.")]
    NoEndpoint,
    /// The request cannot be formed from what the caller supplied.
    #[error("{0}")]
    InvalidInput(String),
}

impl ApiError {
    pub(crate) fn decode(message: impl std::fmt::Display) -> Self {
        Self::Decode(message.to_string())
    }

    pub(crate) fn rejected(message: impl std::fmt::Display) -> Self {
        Self::Rejected(message.to_string())
    }

    pub(crate) fn invalid(message: impl std::fmt::Display) -> Self {
        Self::InvalidInput(message.to_string())
    }

    pub(crate) fn wrong_network(message: impl std::fmt::Display) -> Self {
        Self::WrongNetwork(message.to_string())
    }

    /// Whether another endpoint, or the same one later, might answer.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Transport(_) => true,
            Self::Status { status, .. } => *status == 429 || *status >= 500,
            _ => false,
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::Decode(format!("json decode: {error}"))
    }
}

impl From<hex::FromHexError> for ApiError {
    fn from(error: hex::FromHexError) -> Self {
        Self::Decode(format!("hex decode: {error}"))
    }
}

/// A field the answer should have carried and did not.
pub(crate) trait OrDecode<T> {
    fn or_decode(self, what: &str) -> Result<T, ApiError>;
}

impl<T> OrDecode<T> for Option<T> {
    fn or_decode(self, what: &str) -> Result<T, ApiError> {
        self.ok_or_else(|| ApiError::Decode(what.to_string()))
    }
}

impl From<ApiError> for crate::error::SpectraBridgeError {
    fn from(error: ApiError) -> Self {
        let message = error.to_string();
        match error {
            ApiError::Transport(_) => Self::Network { reason: message },
            ApiError::Status { .. } if error.is_transient() => Self::Network { reason: message },
            ApiError::Decode(_) => Self::Decode { reason: message },
            ApiError::InvalidInput(_) | ApiError::WrongNetwork(_) | ApiError::NoEndpoint => {
                Self::InvalidInput {
                    reason: message.into(),
                }
            }
            ApiError::Status { .. } | ApiError::Rejected(_) => Self::Failure {
                reason: message.into(),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/error.rs"]
mod tests;
