//! The registration a stake opens with on Babylon Genesis:
//! `babylon.btcstaking.v1.MsgCreateBTCDelegation`, carrying the staking
//! transaction before it is on Bitcoin, the staker's pre-signed slashing
//! transactions and its proof of possession.

use prost::Message as _;

pub(crate) const MSG_CREATE_BTC_DELEGATION: &str = "/babylon.btcstaking.v1.MsgCreateBTCDelegation";

/// The protobuf messages a registration is written in, field for field.
pub(crate) mod proto {
    /// `babylon.btcstaking.v1.BIP322Sig`.
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct Bip322Sig {
        #[prost(string, tag = "1")]
        pub address: String,
        #[prost(bytes = "vec", tag = "2")]
        pub sig: Vec<u8>,
    }

    /// `babylon.btcstaking.v1.ProofOfPossessionBTC`.
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct ProofOfPossessionBtc {
        #[prost(int32, tag = "1")]
        pub btc_sig_type: i32,
        #[prost(bytes = "vec", tag = "2")]
        pub btc_sig: Vec<u8>,
    }

    /// `babylon.btcstaking.v1.MsgCreateBTCDelegation`, with no inclusion
    /// proof: a registration made before the staking transaction is on
    /// Bitcoin.
    #[derive(Clone, PartialEq, prost::Message)]
    pub struct MsgCreateBtcDelegation {
        #[prost(string, tag = "1")]
        pub staker_addr: String,
        #[prost(message, optional, tag = "2")]
        pub pop: Option<ProofOfPossessionBtc>,
        #[prost(bytes = "vec", tag = "3")]
        pub btc_pk: Vec<u8>,
        #[prost(bytes = "vec", repeated, tag = "4")]
        pub fp_btc_pk_list: Vec<Vec<u8>>,
        #[prost(uint32, tag = "5")]
        pub staking_time: u32,
        #[prost(int64, tag = "6")]
        pub staking_value: i64,
        #[prost(bytes = "vec", tag = "7")]
        pub staking_tx: Vec<u8>,
        #[prost(bytes = "vec", tag = "9")]
        pub slashing_tx: Vec<u8>,
        #[prost(bytes = "vec", tag = "10")]
        pub delegator_slashing_sig: Vec<u8>,
        #[prost(uint32, tag = "11")]
        pub unbonding_time: u32,
        #[prost(bytes = "vec", tag = "12")]
        pub unbonding_tx: Vec<u8>,
        #[prost(int64, tag = "13")]
        pub unbonding_value: i64,
        #[prost(bytes = "vec", tag = "14")]
        pub unbonding_slashing_tx: Vec<u8>,
        #[prost(bytes = "vec", tag = "15")]
        pub delegator_unbonding_slashing_sig: Vec<u8>,
    }
}

/// What a registration says, each transaction in its consensus bytes.
pub(crate) struct Registration<'a> {
    pub staker_address: &'a str,
    /// The staker's Bitcoin address and its BIP-322 signature over
    /// `staker_address`.
    pub pop_address: &'a str,
    pub pop_signature: Vec<u8>,
    pub staker_key: [u8; 32],
    pub finality_providers: &'a [[u8; 32]],
    pub staking_time: u32,
    pub staking_value: u64,
    pub staking_tx: Vec<u8>,
    pub slashing_tx: Vec<u8>,
    pub slashing_signature: [u8; 64],
    pub unbonding_time: u32,
    pub unbonding_tx: Vec<u8>,
    pub unbonding_value: u64,
    pub unbonding_slashing_tx: Vec<u8>,
    pub unbonding_slashing_signature: [u8; 64],
}

impl Registration<'_> {
    /// The message's protobuf bytes.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, crate::send::error::SendError> {
        let value = |amount: u64| {
            i64::try_from(amount).map_err(|_| {
                crate::send::error::SendError::invalid("Amount exceeds protocol range")
            })
        };
        Ok(proto::MsgCreateBtcDelegation {
            staker_addr: self.staker_address.to_string(),
            pop: Some(proto::ProofOfPossessionBtc {
                btc_sig_type: super::pop::BIP322,
                btc_sig: proto::Bip322Sig {
                    address: self.pop_address.to_string(),
                    sig: self.pop_signature.clone(),
                }
                .encode_to_vec(),
            }),
            btc_pk: self.staker_key.to_vec(),
            fp_btc_pk_list: self
                .finality_providers
                .iter()
                .map(|key| key.to_vec())
                .collect(),
            staking_time: self.staking_time,
            staking_value: value(self.staking_value)?,
            staking_tx: self.staking_tx.clone(),
            slashing_tx: self.slashing_tx.clone(),
            delegator_slashing_sig: self.slashing_signature.to_vec(),
            unbonding_time: self.unbonding_time,
            unbonding_tx: self.unbonding_tx.clone(),
            unbonding_value: value(self.unbonding_value)?,
            unbonding_slashing_tx: self.unbonding_slashing_tx.clone(),
            delegator_unbonding_slashing_sig: self.unbonding_slashing_signature.to_vec(),
        }
        .encode_to_vec())
    }
}
