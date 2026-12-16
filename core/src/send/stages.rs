//! Durable, secret-free transaction artifacts. Protocol fields stay typed.

use crate::amount::units_u128;
use crate::send::error::SendError;
use serde::{Deserialize, Serialize};

/// Wallet-owned account UTXO source, kept with each reviewed input so signing
/// derives the exact key and checks ownership again after a restart.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct UtxoSendSource {
    pub address: String,
    pub derivation_path: Option<String>,
    pub script_pubkey: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UtxoPreparedInput {
    pub source: UtxoSendSource,
    pub utxo: crate::api::utxo::UtxoInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedAccountUtxoTransaction {
    pub inputs: Vec<UtxoPreparedInput>,
    pub amount: u64,
    pub fee: u64,
    pub recipient_script: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum PreparedPayload {
    Evm(super::evm::PreparedEvmTransaction),
    /// A transparent transfer from a wallet account's addresses, on every
    /// account UTXO network without a protocol stage of its own.
    AccountTransfer(super::account_utxo::PreparedAccountTransfer),
    Icp(super::icp_stages::PreparedIcpTransaction),
    IcpStaking(super::icp_staking::PreparedIcpStaking),
    Monero(super::monero_local::PreparedMoneroTransaction),
    Litecoin(PreparedAccountUtxoTransaction),
    Peercoin(PreparedAccountUtxoTransaction),
    Near {
        public_key: [u8; 32],
        nonce: u64,
        block_hash: [u8; 32],
        #[serde(with = "units_u128")]
        amount: u128,
        token_contract: Option<String>,
        #[serde(with = "units_u128")]
        fee_budget: u128,
        /// The yoctoNEAR a token send deposits to register its recipient
        /// with the token first; `None` when the token has registered it.
        #[serde(with = "units_u128::option")]
        registration_deposit: Option<u128>,
    },
    NearFunctionCall(super::near::PreparedNearFunctionCall),
    NearDeleteKey(super::near::PreparedNearDeleteKey),
    Ton {
        seqno: u32,
        #[serde(with = "units_u128")]
        amount: u128,
        valid_until: u32,
        jetton: Option<super::ton::PreparedJettonTransfer>,
    },
    Xrp {
        sequence: u32,
        fee_drops: u64,
        amount_drops: u64,
    },
    Stellar {
        sequence: u64,
        fee_stroops: u64,
        amount_stroops: i64,
    },
    /// Pays an XRP Ledger issued currency to the artifact's recipient.
    XrpIssuedPayment(super::xrp_issued::PreparedXrpIssuedPayment),
    /// Pays a Stellar credit asset to the artifact's recipient.
    StellarAssetPayment(super::stellar_issued::PreparedStellarAssetPayment),
    /// Opens or removes the sender's XRP Ledger trust line.
    XrpTrustSet(super::xrp_issued::PreparedXrpTrustSet),
    /// Opens or removes the sender's Stellar trustline.
    StellarChangeTrust(super::stellar_issued::PreparedStellarChangeTrust),
    /// Deletes the sender's XRP account into the artifact's recipient.
    XrpAccountDelete {
        sequence: u32,
        fee_drops: u64,
    },
    /// Merges the sender's Stellar account into the artifact's recipient.
    StellarAccountMerge {
        sequence: u64,
        fee_stroops: u64,
    },
    Substrate(super::polkadot::PreparedPolkadotTransaction),
    Cardano(super::cardano::PreparedCardanoTransaction),
    Solana(super::solana::PreparedSolanaTransaction),
    SolanaAccountClosure(super::solana::PreparedSolanaAccountClosure),
    Tron(super::tron::PreparedTronTransfer),
    Aptos(super::aptos::PreparedAptosTransfer),
    /// A Cosmos SDK network's own coin, sent with a bank `MsgSend`.
    Cosmos(super::cosmos::PreparedCosmosTransfer),
    /// A payment of ALGO.
    Algorand(super::algorand::PreparedAlgorandPayment),
    /// VET or a VIP-180 token on VeChainThor, in a dynamic-fee transaction.
    Vechain(super::vechain::PreparedVechainTransfer),
    /// FIL, sent from a secp256k1 account.
    Filecoin(super::filecoin::PreparedFilecoinMessage),
    /// Tez, with the reveal of the sender's key ahead of it while the key
    /// is not on chain.
    Tezos(super::tezos::PreparedTezosTransfer),
    /// An ERC-20 transfer on Starknet, behind its account's deployment
    /// while the account has none.
    Starknet(super::starknet::PreparedStarknetTransfer),
    /// HBAR, sent with a `CryptoTransfer` signed for a few consensus nodes.
    Hedera(super::hedera::PreparedHederaTransfer),
    Sui(super::sui::PreparedSuiTransfer),
    SuiMerge(super::sui::PreparedSuiMerge),
    /// A Zcash transaction that touches the shielded pools, as librustzcash
    /// proposed it.
    ZcashShielded(super::zcash_shielded::PreparedZcashShielded),
    /// A payment out of a Litecoin wallet's MWEB funds, to an MWEB address
    /// or by a peg-out.
    LitecoinMweb(super::litecoin_mweb::prepared::PreparedMwebSpend),
    /// A Litecoin payment from transparent funds to an MWEB address.
    LitecoinPegIn(super::litecoin_mweb::prepared::PreparedPegIn),
    /// A Bitcoin stake through Babylon Genesis, its unbonding or a
    /// withdrawal of its bitcoin.
    Babylon(crate::staking::babylon::PreparedBabylon),
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Enum, PartialEq, Eq)]
pub enum SendStage {
    Prepared,
    Signed,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Enum, PartialEq, Eq)]
pub enum SubmissionOutcome {
    Accepted,
    Rejected,
    Uncertain,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct BroadcastAttempt {
    pub endpoint: String,
    pub attempted_at: f64,
    pub outcome: SubmissionOutcome,
    pub transaction_hash: Option<String>,
    pub detail: String,
}

/// Build-time advisories, bound to the immutable transaction and retained on resume.
#[derive(Debug, Clone, Default, Serialize, Deserialize, uniffi::Record)]
pub struct SendArtifactReview {
    /// What the review says before signing, in the order it says it.
    pub warnings: Vec<ReviewWarning>,
    pub staking: Option<crate::staking::StakingReview>,
    /// What the asset's own rules do to the transfer, when they do more than
    /// move the amount.
    pub transfer_terms: Option<AssetTransferTerms>,
    /// What the transaction pays the network, when it is known at review.
    #[uniffi(default = None)]
    pub network_fee: Option<NetworkFee>,
    /// The amount and that fee together, when the fee is paid in the sent
    /// asset: what leaves the wallet.
    #[uniffi(default = None)]
    pub total: Option<String>,
}

impl SendArtifactReview {
    /// A transfer's review: the reasons it looks risky, what its EVM
    /// contract checks found, and a destination that is the user's own.
    pub(crate) fn of_transfer(
        risks: Vec<crate::send::flow::HighRiskSendWarning>,
        contracts: Vec<crate::send::flow::EvmRecipientPreflightWarning>,
        own_address: bool,
    ) -> Self {
        let warnings = risks
            .into_iter()
            .map(|warning| ReviewWarning::Risk { warning })
            .chain(
                contracts
                    .into_iter()
                    .map(|warning| ReviewWarning::Contract { warning }),
            )
            .chain(own_address.then_some(ReviewWarning::OwnAddress))
            .collect();
        Self {
            warnings,
            ..Self::default()
        }
    }

    /// Adopt what the asset's rules do to the transfer, read from the
    /// prepared transaction, and say each part of it before signing.
    pub(crate) fn adopt_transfer_terms(&mut self, terms: Option<AssetTransferTerms>) {
        if let Some(terms) = &terms {
            if terms.fee != "0" {
                self.warnings.push(ReviewWarning::TokenFee {
                    fee: terms.fee.clone(),
                    received: terms.received.clone(),
                });
            }
            if let Some(amount) = &terms.carried_native {
                self.warnings.push(ReviewWarning::CarriesNative {
                    amount: amount.clone(),
                });
            }
            if let Some(deposit) = &terms.recipient_registration {
                self.warnings.push(ReviewWarning::RegistersRecipient {
                    deposit: deposit.clone(),
                });
            }
            if let Some(program) = &terms.hook_program {
                self.warnings.push(ReviewWarning::TransferHook {
                    program: program.clone(),
                });
            }
        }
        self.transfer_terms = terms;
    }
}

/// Something a review says before a transaction is signed. Which apply, and
/// in what order, are core's, so every page that reviews an artifact — the
/// composer, its signing prompt, a wallet tool's sheet — says the same
/// things. Front ends word each one; a new one is a compile error on every
/// front end that has not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewWarning {
    /// A reason the send looks risky.
    Risk {
        warning: crate::send::flow::HighRiskSendWarning,
    },
    /// A reason the EVM recipient or token contract looks wrong.
    Contract {
        warning: crate::send::flow::EvmRecipientPreflightWarning,
    },
    /// The destination is one of the user's own wallets: a self-send, which
    /// is to be meant.
    OwnAddress,
    /// The asset's rules take `fee` of the amount on the way, and the
    /// recipient receives `received`, both exact decimals of the asset.
    TokenFee { fee: String, received: String },
    /// `amount` of the network's coin goes with the token, the least its
    /// output can hold, and the recipient keeps it.
    CarriesNative { amount: String },
    /// The token has not registered the recipient: the send registers it
    /// first, depositing `deposit` of the network's coin with the token.
    RegistersRecipient { deposit: String },
    /// The token runs `program` on every transfer, and it can refuse this one.
    TransferHook { program: String },
    /// A TEX address is paid through a one-time transparent address of the
    /// wallet's own (ZIP-320): two transactions, the second sent once the
    /// first is accepted. `amount` waits at that address, to be shielded
    /// back, should the second never be mined.
    TexHop { amount: String },
}

/// What a reviewed transaction pays the network, in its own coin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct NetworkFee {
    /// An exact decimal of the network's coin.
    pub amount: String,
    /// How `amount` relates to what the network charges.
    pub bound: FeeBound,
    /// `amount` in the display currency when the transaction was built, when
    /// the coin had a quote.
    pub value: Option<f64>,
}

impl NetworkFee {
    /// `units` of `chain`'s coin, valued when the review is stored.
    pub(crate) fn of_units(chain: crate::registry::Chain, units: u128, bound: FeeBound) -> Self {
        Self {
            amount: crate::amount::decimal::from_units(units, u32::from(chain.native_decimals())),
            bound,
            value: None,
        }
    }
}

/// How a reviewed fee relates to what the network charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum FeeBound {
    /// What the quote the transaction was built from estimated, or the
    /// fee the built transaction was priced at where its stage prices it.
    Estimate,
    /// What the signed transaction pays.
    Exact,
    /// The most it can cost: the network charges what it uses, up to this.
    AtMost,
}

/// What an asset's rules do to a transfer beyond moving the amount: a fee
/// its token program or issuer takes on the way, and a program it runs that
/// can refuse the transfer. Read from the prepared transaction, so the review
/// digest binds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AssetTransferTerms {
    /// The most that leaves the sender, as an exact decimal of the asset.
    pub debited: String,
    /// What arrives at the recipient.
    pub received: String,
    /// What the asset's rules take between the two.
    pub fee: String,
    /// A program the asset runs on every transfer: a Solana transfer hook.
    pub hook_program: Option<String>,
    /// The network's own coin that travels with the asset and stays with
    /// the recipient, as an exact decimal: the minimum ADA a Cardano output
    /// holding the asset needs.
    pub carried_native: Option<String>,
    /// The network's own coin the sender deposits with the token to register
    /// a recipient it does not yet hold, as an exact decimal: a NEP-141
    /// token's NEP-145 storage deposit.
    #[uniffi(default = None)]
    pub recipient_registration: Option<String>,
}

impl PreparedPayload {
    /// The asset's transfer terms, read from what will be signed;
    /// `token_decimals` are the sent token's.
    pub(crate) fn transfer_terms(&self, token_decimals: Option<u32>) -> Option<AssetTransferTerms> {
        match self {
            Self::Solana(prepared) => prepared.token.as_ref()?.terms(),
            Self::XrpIssuedPayment(prepared) => prepared.terms(),
            Self::Cardano(prepared) => prepared.terms(token_decimals?),
            Self::Near {
                amount,
                token_contract: Some(_),
                registration_deposit: Some(deposit),
                ..
            } => {
                let sent = crate::amount::decimal::from_units(*amount, token_decimals?);
                Some(AssetTransferTerms {
                    debited: sent.clone(),
                    received: sent,
                    fee: "0".into(),
                    hook_program: None,
                    carried_native: None,
                    recipient_registration: Some(crate::amount::decimal::from_units(
                        *deposit,
                        u32::from(crate::registry::Chain::Near.native_decimals()),
                    )),
                })
            }
            _ => None,
        }
    }
}

/// What a transaction built from a wallet's page does when it is not a
/// transfer. Each is bound into the review digest, and `StoredSend::validate`
/// checks the prepared payload is exactly that operation and nothing else.
/// Its fee is the review's, read from the prepared payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum WalletOperation {
    /// Sets an ERC-20 allowance back to zero: `recipient` and `asset` are
    /// the token, and the prepared call is `approve(spender, 0)` on it.
    RevokeApproval { token: String, spender: String },
    /// Closes the account: it is removed and everything it holds, less the
    /// fee, goes to `destination`, the artifact's recipient; `amount` is
    /// what it held at the build, less the fee.
    CloseAccount {
        destination: String,
        /// The reserve the account held, which goes to the destination with
        /// the rest, as an exact decimal of the native coin.
        reserve: String,
        /// Objects the network deletes with the account: offers, tickets, a
        /// signer list. Always none on Stellar, which refuses to merge them.
        removed_objects: u64,
    },
    /// Closes empty token accounts into their owner, returning their rent:
    /// the owner is the recipient and `amount` the rent.
    CloseTokenAccounts {
        /// The closed accounts.
        accounts: Vec<String>,
        /// The rent they return, as an exact decimal of SOL.
        rent: String,
    },
    /// Merges a Sui coin type's objects into one: the account is the
    /// recipient and nothing leaves it.
    MergeCoins {
        coin_type: String,
        /// How many objects become one.
        objects: u64,
    },
    /// Opens a trust line (XRP Ledger) or trustline (Stellar) so the account
    /// can hold an issued asset: the account is the recipient and nothing
    /// leaves it but the fee.
    TrustAsset {
        /// `CODE.rIssuer` or `CODE:ISSUER`.
        asset: String,
        /// The reserve the line locks, as an exact decimal of the native coin.
        reserve: String,
    },
    /// Removes an empty trust line, freeing its reserve.
    RemoveTrustLine {
        asset: String,
        /// The reserve the line held, as an exact decimal of the native coin.
        reserve: String,
    },
    /// Sends an NFT: the artifact's recipient receives it and its `amount` is
    /// the quantity, a whole number. On an EVM network the prepared call is
    /// the collection's `safeTransferFrom` from the wallet, with no value; on
    /// Cardano, a native-asset transfer whose first output pays the recipient
    /// the token with the minimum ADA it needs; on Bitcoin, an account
    /// transfer spending the inscription's output first and paying all of it
    /// to the recipient first.
    TransferNft {
        /// The collection's contract, which the transaction calls; a Cardano
        /// NFT's policy, in hex; an inscription's id, `<txid>i<index>`.
        contract: String,
        standard: crate::registry::NftStandard,
        /// The token's id, a whole number in decimal; a Cardano NFT's asset
        /// name, in hex; an inscription's number.
        token_id: String,
        /// How many: one for an ERC-721 token.
        quantity: String,
        /// The collection's name as its contract gives it, or a Cardano
        /// NFT's own name as its metadata does; or empty.
        collection: String,
    },
    /// Moves a Zcash wallet's transparent funds into its own shielded pool:
    /// the recipient is the wallet's unified address and `amount` what
    /// arrives there.
    ShieldTransparent {
        /// What arrives in the shielded pool, as an exact decimal of ZEC.
        amount: String,
    },
    /// Pays the recipient the amount from a Zcash wallet's shielded funds.
    ShieldedPayment {
        /// The text memo a shielded recipient reads, exactly as it is signed.
        memo: Option<String>,
    },
    /// Deletes one of a NEAR account's function-call keys: the account is
    /// the recipient, and the dapp the key could call loses that access.
    DeleteAccessKey {
        /// The deleted key, as `ed25519:…`.
        public_key: String,
        /// The contract the key could call.
        receiver: String,
    },
    /// Unregisters a NEAR account from a token contract it holds none of
    /// (NEP-145 `storage_unregister`, never with `force`), returning the
    /// storage deposit the contract held: the account is the recipient and
    /// `amount` the deposit.
    RefundTokenStorage {
        /// The token contract, which the transaction calls.
        contract: String,
        /// The deposit returned, as an exact decimal of NEAR.
        refund: String,
    },
    /// Replaces the wallet's own pending Bitcoin transaction (BIP-125),
    /// spending every input it spent again at a higher fee. A speed-up pays
    /// the same recipients, amounts and memo with less change; a cancel
    /// pays everything back to the wallet's own address, the recipient, and
    /// `amount` is what returns.
    ReplaceTransaction {
        /// The replaced transaction's id.
        replaced: String,
        cancel: bool,
    },
    /// Speeds up a pending Bitcoin transaction that pays the wallet by
    /// spending its output to the wallet's own address, the recipient, at a
    /// fee that lifts the two together (child pays for parent): `amount` is
    /// what arrives.
    ChildPaysForParent {
        /// The pending transaction's id.
        parent: String,
        /// Its output the child spends first.
        vout: u32,
        /// What the parent and the child pay together per virtual byte, in
        /// sat/vB.
        package_fee_rate: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SendArtifact {
    pub id: String,
    pub revision: u64,
    pub stage: SendStage,
    pub wallet_id: String,
    pub chain_id: crate::registry::Chain,
    pub sender: String,
    pub recipient: String,
    /// The XRP destination tag, Stellar memo or TON comment the transaction
    /// carries to the recipient, or a Bitcoin transaction's `OP_RETURN`
    /// text: the request's, reviewed with it.
    pub memo: Option<super::payment_memo::PaymentMemo>,
    /// What `recipient` is paid: the first payment.
    pub amount: String,
    /// The recipients a Bitcoin, Monero or Zcash transaction pays after
    /// `recipient`, in order, a Zcash shielded payment's each with its
    /// memo: the request's, reviewed with it.
    pub additional_payments: Vec<super::SendPayment>,
    /// Native symbol or exact token contract/mint identity.
    pub asset: String,
    /// What the asset is called on screen: the coin's symbol, the known
    /// token's symbol, or the contract when no known token claims it.
    pub symbol: String,
    pub staking: Option<crate::staking::StakingRequest>,
    /// What the transaction does when it is a wallet operation rather than
    /// a transfer.
    pub operation: Option<WalletOperation>,
    pub created_at: f64,
    /// Fingerprint of the complete immutable prepared content, confirmed by Sign.
    pub review_digest: String,
    pub review: SendArtifactReview,
    /// The prepared transaction field by field, exactly as it will be
    /// signed: derived from the typed content, never read back from a
    /// stored row.
    #[serde(skip_deserializing)]
    pub prepared_fields: Vec<super::prepared_fields::PreparedField>,
    pub signing_payload_hex: String,
    pub signed_payload: Option<String>,
    pub transaction_hash: Option<String>,
    pub attempts: Vec<BroadcastAttempt>,
    pub selected_endpoints: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct StoredSend {
    pub view: SendArtifact,
    pub request: super::SendExecutionRequest,
    pub prepared: PreparedPayload,
    pub submission: Option<super::payload::PreparedSubmission>,
    pub signed_digest: Option<String>,
    pub substrate_verified_through: Option<u64>,
    pub icp_staking_receipts: Vec<super::icp_staking::IcpStakingReceipt>,
}

/// What a newly prepared artifact says beyond its request. The rest of its
/// view — wallet, network, recipient, amount and memo — is the request's,
/// which [`StoredSend::validate`] holds it to anyway.
pub(crate) struct NewArtifact {
    pub request: super::SendExecutionRequest,
    pub prepared: PreparedPayload,
    pub sender: String,
    pub asset: String,
    pub symbol: String,
    pub staking: Option<crate::staking::StakingRequest>,
    pub operation: Option<WalletOperation>,
    pub review: SendArtifactReview,
    pub signing_payload_hex: String,
}

impl StoredSend {
    /// An artifact as a row stores it, its view's prepared fields derived
    /// from its typed content.
    pub(crate) fn decode(row: &str) -> Result<Self, serde_json::Error> {
        let mut stored: Self = serde_json::from_str(row)?;
        stored.view.prepared_fields = super::prepared_fields::prepared_fields(&stored.prepared)?;
        Ok(stored)
    }

    /// A prepared artifact nothing has signed or sent yet, its review digest
    /// committing to everything it holds. A wallet operation's fee is read
    /// from its prepared payload; `value_fee` prices the fee in the display
    /// currency where the review has not.
    pub fn prepared(
        new: NewArtifact,
        value_fee: impl FnOnce(&str) -> Option<f64>,
    ) -> Result<Self, SendError> {
        let NewArtifact {
            request,
            prepared,
            sender,
            asset,
            symbol,
            staking,
            operation,
            review,
            signing_payload_hex,
        } = new;
        let mut stored = Self {
            view: SendArtifact {
                id: crate::store::new_id(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: request.wallet_id.clone(),
                chain_id: request.chain_id,
                sender,
                recipient: request.to_address.clone(),
                memo: request.memo.clone(),
                amount: request.amount_str.clone(),
                additional_payments: request.additional_payments.clone(),
                asset,
                symbol,
                staking,
                operation,
                created_at: crate::store::now_unix().floor(),
                review_digest: String::new(),
                review,
                prepared_fields: super::prepared_fields::prepared_fields(&prepared)?,
                signing_payload_hex,
                signed_payload: None,
                transaction_hash: None,
                attempts: Vec::new(),
                selected_endpoints: Vec::new(),
            },
            request,
            prepared,
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: Vec::new(),
        };
        if let Some(operation) = &stored.view.operation {
            let (units, bound) = stored
                .operation_fee(operation)?
                .ok_or_else(|| SendError::invalid("The wallet operation was altered"))?;
            stored.view.review.network_fee =
                Some(NetworkFee::of_units(stored.view.chain_id, units, bound));
        }
        if let Some(fee) = &mut stored.view.review.network_fee
            && fee.value.is_none()
        {
            fee.value = value_fee(&fee.amount);
        }
        stored.view.review_digest = stored.digest()?;
        Ok(stored)
    }

    pub fn digest(&self) -> Result<String, SendError> {
        use sha2::Digest;
        let bytes = serde_json::to_vec(&(
            &self.request,
            &self.prepared,
            &self.view.sender,
            &self.view.id,
            self.view.created_at,
            &self.view.signing_payload_hex,
            &self.view.asset,
            &self.view.symbol,
            &self.view.staking,
            &self.view.operation,
            &self.view.review,
        ))?;
        Ok(hex::encode(sha2::Sha256::digest(bytes)))
    }
    pub fn submission_digest(&self) -> Result<Option<String>, SendError> {
        use sha2::Digest;
        self.submission
            .as_ref()
            .map(|s| serde_json::to_vec(s).map(|bytes| hex::encode(sha2::Sha256::digest(bytes))))
            .transpose()
            .map_err(SendError::invalid)
    }
    pub fn validate(&self) -> Result<(), SendError> {
        let mut receipt_ids = std::collections::HashSet::new();
        for receipt in &self.icp_staking_receipts {
            if !receipt_ids.insert(&receipt.request_id) {
                return Err(SendError::invalid("Duplicate ICP execution proof"));
            }
            receipt.validate()?;
            let PreparedPayload::IcpStaking(prepared) = &self.prepared else {
                return Err(SendError::invalid(
                    "ICP execution proof attached to another protocol",
                ));
            };
            let active: &[super::icp_staking::SignedIcpStakingCall] =
                match self.submission.as_ref().map(|s| &s.payload) {
                    None => &[],
                    Some(super::payload::SignedPayload::IcpStaking(calls)) => calls,
                    Some(_) => {
                        return Err(SendError::invalid(
                            "Staking was not signed as ICP ingress calls",
                        ));
                    }
                };
            let controller = hex::decode(&prepared.controller_hex)?;
            for call in active
                .iter()
                .chain(&prepared.completed_calls)
                .chain(&prepared.prior_calls)
            {
                call.validated_argument(&controller)?;
            }
            if !active
                .iter()
                .chain(&prepared.completed_calls)
                .chain(&prepared.prior_calls)
                .any(|call| receipt.matches(call))
            {
                return Err(SendError::invalid(
                    "ICP execution proof is not bound to this artifact",
                ));
            }
        }
        if self.request.password.is_some() || self.digest()? != self.view.review_digest {
            return Err(SendError::Invalid(
                "Prepared transaction was altered; build and review again".into(),
            ));
        }
        if self.request.wallet_id != self.view.wallet_id
            || self.request.chain_id != self.view.chain_id
            || self.request.to_address != self.view.recipient
            || self.request.memo != self.view.memo
            || self.request.amount_str != self.view.amount
            || self.request.additional_payments != self.view.additional_payments
        {
            return Err(SendError::Invalid(
                "Transaction identity was altered".into(),
            ));
        }
        if self.view.staking.as_ref().is_some_and(|intent| {
            intent.wallet_id != self.view.wallet_id || intent.chain_id != self.view.chain_id
        }) {
            return Err(SendError::invalid("Staking wallet or network was altered"));
        }
        self.validate_operation()?;
        self.validate_transfer()?;
        if self.submission_digest()? != self.signed_digest {
            return Err(SendError::Invalid(
                "Transaction artifact content was altered".into(),
            ));
        }
        match (&self.submission, &self.view.stage) {
            (None, SendStage::Prepared)
                if self.view.signed_payload.is_none() && self.view.transaction_hash.is_none() => {}
            (Some(signed), SendStage::Signed)
                if self.view.signed_payload == Some(signed.payload.to_string())
                    && self.view.transaction_hash == signed.transaction_hash => {}
            _ => {
                return Err(SendError::Invalid(
                    "Transaction stage does not match its signed content".into(),
                ));
            }
        }
        Ok(())
    }
}

impl StoredSend {
    /// An MWEB payment or peg-in pays the reviewed recipient the reviewed
    /// amount, and is one Litecoin Core relays.
    fn validate_litecoin_mweb(&self) -> Result<(), SendError> {
        let chain = self.view.chain_id;
        let (recipient, amount) = match &self.prepared {
            PreparedPayload::LitecoinMweb(prepared) => {
                prepared.check(chain)?;
                (&prepared.recipient, prepared.amount)
            }
            PreparedPayload::LitecoinPegIn(prepared) => {
                prepared.check(chain)?;
                (&prepared.recipient, prepared.amount)
            }
            _ => return Ok(()),
        };
        if *recipient != self.view.recipient
            || crate::amount::decimal::from_units(u128::from(amount), 8) != self.view.amount
            || self.view.asset != chain.coin_symbol()
        {
            return Err(SendError::invalid("Transaction identity was altered"));
        }
        Ok(())
    }

    /// A Monero transaction pays the reviewed recipient and each further
    /// one the reviewed amounts, in order, for the reviewed exact fee.
    fn validate_monero(&self) -> Result<(), SendError> {
        let PreparedPayload::Monero(prepared) = &self.prepared else {
            return Ok(());
        };
        let chain = self.view.chain_id;
        let decimals = u32::from(chain.native_decimals());
        let reviewed = std::iter::once((&self.view.recipient, &self.view.amount)).chain(
            self.view
                .additional_payments
                .iter()
                .map(|payment| (&payment.address, &payment.amount)),
        );
        let fee = NetworkFee::of_units(chain, u128::from(prepared.fee), FeeBound::Exact);
        if prepared.sender != self.view.sender
            || prepared.payments.len() != 1 + self.view.additional_payments.len()
            || !prepared
                .payments
                .iter()
                .zip(reviewed)
                .all(|(paid, (address, amount))| {
                    paid.address == *address
                        && crate::amount::decimal::from_units(u128::from(paid.amount), decimals)
                            == *amount
                })
            || self
                .view
                .review
                .network_fee
                .as_ref()
                .is_none_or(|reviewed| reviewed.amount != fee.amount || reviewed.bound != fee.bound)
        {
            return Err(SendError::invalid("Transaction identity was altered"));
        }
        Ok(())
    }

    /// A transfer's payload pays what its view shows. The digest is unkeyed,
    /// so a row rewritten with it recomputed passes it: each recipient,
    /// amount, asset and memo the payload carries must be the view's, and
    /// its fee no more than the review states.
    fn validate_transfer(&self) -> Result<(), SendError> {
        if self.view.operation.is_some() || self.view.staking.is_some() {
            return Ok(());
        }
        let chain = self.view.chain_id;
        let asset = self
            .request
            .contract_address
            .clone()
            .unwrap_or_else(|| chain.coin_symbol().into());
        if self.view.asset != asset
            || self.view.review.transfer_terms != self.expected_transfer_terms()
            || !self.transfer_matches().unwrap_or(false)
        {
            return Err(SendError::invalid("Transaction identity was altered"));
        }
        Ok(())
    }

    /// What the asset's rules do to the transfer, read from the payload as
    /// the build reads it. A rune's send carries the least output to its
    /// recipient, which its first output holds.
    fn expected_transfer_terms(&self) -> Option<AssetTransferTerms> {
        let decimals = self.request.token_decimals;
        match (&self.prepared, &self.request.contract_address, decimals) {
            (PreparedPayload::AccountTransfer(prepared), Some(_), Some(places)) => {
                let sent = crate::amount::decimal::from_units(
                    crate::amount::input::parse_raw_amount(&self.view.amount, places).ok()?,
                    places,
                );
                let carried = prepared.outputs.first().map_or(0, |(_, value)| *value);
                Some(AssetTransferTerms {
                    debited: sent.clone(),
                    received: sent,
                    fee: "0".into(),
                    hook_program: None,
                    carried_native: Some(crate::amount::decimal::from_units(
                        u128::from(carried),
                        u32::from(self.view.chain_id.native_decimals()),
                    )),
                    recipient_registration: None,
                })
            }
            _ => self.prepared.transfer_terms(decimals),
        }
    }

    /// Whether `units` of the network's coin are no more than the fee the
    /// review states, where it states one.
    fn fee_within(&self, units: u128) -> bool {
        self.view.review.network_fee.as_ref().is_none_or(|fee| {
            crate::amount::input::parse_raw_amount(
                &fee.amount,
                u32::from(self.view.chain_id.native_decimals()),
            )
            .is_ok_and(|reviewed| units <= reviewed)
        })
    }

    /// Whether the review states `units` of the network's coin as the exact
    /// fee.
    fn fee_exact(&self, units: u128) -> bool {
        self.view.review.network_fee.as_ref().is_some_and(|fee| {
            fee.bound == FeeBound::Exact
                && crate::amount::input::parse_raw_amount(
                    &fee.amount,
                    u32::from(self.view.chain_id.native_decimals()),
                )
                .is_ok_and(|reviewed| units == reviewed)
        })
    }

    /// Whether the prepared payload pays exactly the view's transfer. Where
    /// a payload holds no recipient or memo, its signer reads them from the
    /// request, which [`Self::validate`] holds to the view. Monero payloads
    /// are compared apart and Sui's rebuilt from the request before signing;
    /// a Substrate call, and a payload no transfer builds, is not read here.
    fn transfer_matches(&self) -> Result<bool, SendError> {
        use crate::amount::input::parse_raw_amount;
        use crate::send::payment_memo::PaymentMemo;
        if !matches!(
            self.prepared,
            PreparedPayload::Evm(_)
                | PreparedPayload::AccountTransfer(_)
                | PreparedPayload::Litecoin(_)
                | PreparedPayload::Peercoin(_)
                | PreparedPayload::Xrp { .. }
                | PreparedPayload::XrpIssuedPayment(_)
                | PreparedPayload::Stellar { .. }
                | PreparedPayload::StellarAssetPayment(_)
                | PreparedPayload::Ton { .. }
                | PreparedPayload::Near { .. }
                | PreparedPayload::Tron(_)
                | PreparedPayload::Aptos(_)
                | PreparedPayload::Cosmos(_)
                | PreparedPayload::Algorand(_)
                | PreparedPayload::Vechain(_)
                | PreparedPayload::Filecoin(_)
                | PreparedPayload::Tezos(_)
                | PreparedPayload::Starknet(_)
                | PreparedPayload::Hedera(_)
                | PreparedPayload::Solana(_)
                | PreparedPayload::Cardano(_)
                | PreparedPayload::Icp(_)
        ) {
            return Ok(true);
        }
        let chain = self.view.chain_id;
        let view = &self.view;
        let contract = self.request.contract_address.as_deref();
        let decimals = match contract {
            Some(_) => self.request.token_decimals,
            None => Some(u32::from(chain.native_decimals())),
        };
        let Some(amount) = decimals.and_then(|places| parse_raw_amount(&view.amount, places).ok())
        else {
            return Ok(false);
        };
        let amount_u64 = u64::try_from(amount).ok();
        let plain = view.additional_payments.is_empty() && view.memo.is_none();
        let text_memo = || PaymentMemo::text(view.memo.as_ref(), chain);
        Ok(match &self.prepared {
            PreparedPayload::Evm(prepared) => {
                let call = crate::send::evm::transfer_call(
                    chain,
                    &view.recipient,
                    &view.amount,
                    contract.zip(self.request.token_decimals),
                )
                .ok();
                plain
                    && prepared.chain_id == chain.evm_chain_id()?
                    && call.is_some_and(|call| {
                        prepared.to.eq_ignore_ascii_case(&call.to)
                            && prepared.value_wei == call.value
                            && prepared.data == call.data
                    })
                    && self.fee_within(prepared.maximum_fee_wei()?)
            }
            PreparedPayload::AccountTransfer(prepared) => match contract {
                None => {
                    self.pays_as_reviewed(prepared)? && self.fee_exact(u128::from(prepared.fee))
                }
                Some(rune) => {
                    self.sends_rune_as_viewed(prepared, rune, amount)?
                        && self.fee_exact(u128::from(prepared.fee))
                }
            },
            PreparedPayload::Litecoin(prepared) => {
                plain
                    && contract.is_none()
                    && amount_u64 == Some(prepared.amount)
                    && matches!(
                        crate::send::litecoin_mweb::prepared::CanonicalRecipient::parse(
                            chain,
                            &view.recipient,
                        ),
                        Ok(crate::send::litecoin_mweb::prepared::CanonicalRecipient::Script(script))
                            if script == prepared.recipient_script
                    )
            }
            PreparedPayload::Peercoin(prepared) => {
                plain
                    && contract.is_none()
                    && amount_u64 == Some(prepared.amount)
                    && crate::derivation::utxo_address::parse_utxo_address(chain, &view.recipient)
                        .is_ok_and(|address| address.script_pubkey() == prepared.recipient_script)
            }
            PreparedPayload::Xrp {
                fee_drops,
                amount_drops,
                ..
            } => {
                view.additional_payments.is_empty()
                    && contract.is_none()
                    && amount_u64 == Some(*amount_drops)
                    && self.fee_within(u128::from(*fee_drops))
            }
            PreparedPayload::XrpIssuedPayment(prepared) => {
                view.additional_payments.is_empty()
                    && contract.is_some_and(|asset| {
                        crate::registry::xrpl_amount::XrplIssue::parse(asset)
                            .is_ok_and(|issue| issue.identifier() == prepared.asset)
                    })
                    && crate::registry::xrpl_amount::IouValue::from_decimal(&view.amount)
                        .is_some_and(|value| value.to_decimal() == prepared.amount)
                    && self.fee_within(u128::from(prepared.fee_drops))
            }
            PreparedPayload::Stellar {
                fee_stroops,
                amount_stroops,
                ..
            } => {
                view.additional_payments.is_empty()
                    && contract.is_none()
                    && u128::try_from(*amount_stroops).ok() == Some(amount)
                    && self.fee_within(u128::from(*fee_stroops))
            }
            PreparedPayload::StellarAssetPayment(prepared) => {
                view.additional_payments.is_empty()
                    && contract.is_some_and(|asset| {
                        crate::registry::stellar_asset::StellarAsset::parse(asset)
                            .is_ok_and(|asset| asset.identifier() == prepared.asset)
                    })
                    && u128::try_from(prepared.amount_stroops).ok() == Some(amount)
                    && self.fee_within(u128::from(prepared.fee_stroops))
            }
            PreparedPayload::Ton {
                amount: sent,
                jetton,
                ..
            } => {
                view.additional_payments.is_empty()
                    && *sent == amount
                    && jetton.as_ref().map(|jetton| jetton.master.as_str()) == contract
                    && chain.static_fee_units().is_some_and(|fee| {
                        self.fee_within(
                            fee + jetton
                                .as_ref()
                                .map_or(0, |jetton| u128::from(jetton.attached_nanotons)),
                        )
                    })
            }
            PreparedPayload::Near {
                amount: sent,
                token_contract,
                fee_budget,
                ..
            } => {
                plain
                    && *sent == amount
                    && token_contract.as_deref() == contract
                    && self.fee_within(*fee_budget)
            }
            PreparedPayload::Tron(prepared) => {
                use crate::send::tron::Transfer;
                let to = view.recipient.as_str();
                let transfer = match (contract, amount_u64) {
                    (Some(asset_id), Some(amount))
                        if chain.token_standard_for_identifier(asset_id)
                            == Some(crate::registry::TokenStandard::Trc10) =>
                    {
                        Some(Transfer::Trc10 {
                            asset_id,
                            to,
                            amount,
                        })
                    }
                    (Some(contract), _)
                        if chain.token_standard_for_identifier(contract)
                            != Some(crate::registry::TokenStandard::Trc10) =>
                    {
                        Some(Transfer::Token {
                            contract,
                            to,
                            amount,
                            fee_limit: crate::send::tron::TRC20_FEE_LIMIT_SUN,
                        })
                    }
                    (None, Some(amount)) => Some(Transfer::Native { to, amount }),
                    _ => None,
                };
                plain
                    && transfer.is_some_and(|transfer| {
                        crate::send::tron::encode(&view.sender, transfer, &prepared.reference)
                            .is_ok_and(|reviewed| reviewed.raw == prepared.raw)
                    })
            }
            PreparedPayload::Aptos(prepared) => {
                let network = chain.aptos_chain_id()?;
                plain
                    && prepared.staking_public_key.is_none()
                    && amount_u64.is_some_and(|amount| {
                        crate::send::aptos::prepare_token_transfer(
                            &view.sender,
                            &view.recipient,
                            amount,
                            prepared.sequence,
                            prepared.gas_price,
                            prepared.max_gas,
                            prepared.expiration,
                            network,
                            contract.unwrap_or("0x1::aptos_coin::AptosCoin"),
                        )
                        .is_ok_and(|reviewed| reviewed.message == prepared.message)
                    })
                    && self
                        .fee_within(u128::from(prepared.max_gas) * u128::from(prepared.gas_price))
            }
            PreparedPayload::Cosmos(prepared) => {
                let network = chain.cosmos_network()?;
                view.additional_payments.is_empty()
                    && contract.is_none()
                    && prepared.chain_id == network.chain_id
                    && prepared.denom == network.denom
                    && prepared.recipient.eq_ignore_ascii_case(&view.recipient)
                    && prepared.amount == amount
                    && prepared.memo == text_memo()?
                    && self.fee_within(prepared.fee)
            }
            PreparedPayload::Algorand(prepared) => {
                plain
                    && contract.is_none()
                    && crate::derivation::algorand::decode_address(&view.recipient).is_ok_and(
                        |key| {
                            crate::derivation::algorand::address_from_public_key(&key)
                                == prepared.receiver
                        },
                    )
                    && prepared.amount == amount
                    && self.fee_within(u128::from(prepared.fee))
            }
            PreparedPayload::Vechain(prepared) => {
                let same = |a: Option<&str>, b: Option<&str>| match (a, b) {
                    (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                plain
                    && prepared.chain_tag == chain.thor_network()?.chain_tag()
                    && prepared.recipient.eq_ignore_ascii_case(&view.recipient)
                    && same(prepared.token.as_deref(), contract)
                    && prepared.amount == amount
            }
            PreparedPayload::Filecoin(prepared) => {
                plain
                    && contract.is_none()
                    && prepared.recipient == view.recipient
                    && prepared.value == amount
                    && prepared
                        .maximum_fee()
                        .is_some_and(|fee| self.fee_within(fee))
            }
            PreparedPayload::Tezos(prepared) => {
                plain
                    && contract.is_none()
                    && prepared.destination == view.recipient
                    && prepared.amount == amount
                    && (self.view.review.network_fee.is_none()
                        || prepared
                            .total_fee()
                            .checked_add(prepared.max_burn(chain)?)
                            .is_some_and(|fee| self.fee_within(fee)))
            }
            PreparedPayload::Starknet(prepared) => {
                use crate::derivation::starknet::{decode_address, parse_felt};
                let token = match contract {
                    Some(contract) => decode_address(chain, contract).ok(),
                    None => parse_felt(chain.starknet_network()?.fee_token),
                };
                plain
                    && token == Some(prepared.token)
                    && decode_address(chain, &view.recipient)
                        .is_ok_and(|recipient| recipient == prepared.recipient)
                    && prepared.amount == amount
                    && self.fee_within(prepared.max_fee()?)
            }
            PreparedPayload::Hedera(prepared) => {
                view.additional_payments.is_empty()
                    && contract.is_none()
                    && crate::derivation::hedera::HederaAccountId::parse(chain, &view.recipient)
                        .is_ok_and(|recipient| recipient.to_string() == prepared.recipient)
                    && prepared.amount == amount
                    && prepared.memo == text_memo()?
                    && self.fee_within(prepared.max_fee)
            }
            // The fee is what the message pays the network, read from its
            // bytes; the rent a token payment carries to its recipient's new
            // account is the recipient's, stated with the transfer's terms.
            PreparedPayload::Solana(prepared) => {
                plain
                    && prepared.account_seed.is_none()
                    && prepared.stake_rent.is_none()
                    && self.pays_solana_as_viewed(prepared, contract, decimals, amount_u64)?
                    && super::solana::message_fee_at_most(&prepared.message)
                        .is_some_and(|fee| self.fee_within(u128::from(fee)))
            }
            PreparedPayload::Cardano(prepared) => {
                let sent = |output: &crate::send::cardano::CardanoOutput| match contract {
                    None => u128::from(output.lovelace) == amount && output.assets.is_empty(),
                    Some(asset) => crate::registry::cardano_asset::CardanoAssetId::parse(asset)
                        .is_ok_and(|asset| {
                            matches!(output.assets.as_slice(), [held]
                                    if held.asset == asset.identifier()
                                        && u128::from(held.quantity) == amount)
                        }),
                };
                view.additional_payments.is_empty()
                    && prepared.script.is_none()
                    && prepared.staking.is_none()
                    && prepared.message == crate::send::cardano::message_lines(text_memo()?)
                    && prepared
                        .outputs
                        .split_first()
                        .is_some_and(|(first, change)| {
                            first.address == view.recipient
                                && sent(first)
                                && change.iter().all(|output| output.address == view.sender)
                        })
                    && self.fee_within(u128::from(prepared.fee))
            }
            PreparedPayload::Icp(prepared) => {
                plain
                    && contract.is_none()
                    && prepared.recipient == view.recipient.to_lowercase()
                    && u128::from(prepared.amount) == amount
                    && chain.static_fee_units() == Some(u128::from(prepared.fee))
            }
            _ => true,
        })
    }

    /// Whether a rune's send is the view's: its recipient's output first,
    /// then the wallet's, then the runestone moving exactly the amount of
    /// that rune to the first and the rest to the second, then at most
    /// change to the wallet.
    fn sends_rune_as_viewed(
        &self,
        prepared: &super::account_utxo::PreparedAccountTransfer,
        rune: &str,
        amount: u128,
    ) -> Result<bool, SendError> {
        let chain = self.view.chain_id;
        let Some(rune) = super::runes::RuneId::parse(rune) else {
            return Ok(false);
        };
        let (recipient, silent) = super::account_utxo::payment_script(chain, &self.view.recipient)?;
        let own = super::account_utxo::source_script(chain, &self.view.sender)?;
        let stone = super::runes::transfer_runestone(rune, amount, 0, 1);
        Ok(silent.is_none()
            && self.view.memo.is_none()
            && self.view.additional_payments.is_empty()
            && prepared.silent_payments.is_empty()
            && match prepared.outputs.as_slice() {
                [(paid, _), (returned, _), (runestone, 0), rest @ ..] => {
                    *paid == recipient
                        && *returned == own
                        && *runestone == stone
                        && match rest {
                            [] => true,
                            [(script, _)] => *script == own,
                            _ => false,
                        }
                }
                _ => false,
            })
    }

    /// Whether a Solana transfer's message is the one the view makes: SOL
    /// from the sender to the recipient, or the token's transfer of the
    /// amount between their associated accounts.
    fn pays_solana_as_viewed(
        &self,
        prepared: &super::solana::PreparedSolanaTransaction,
        mint: Option<&str>,
        decimals: Option<u32>,
        amount: Option<u64>,
    ) -> Result<bool, SendError> {
        use crate::derivation::solana::decode_b58_32;
        let (Ok(payer), Ok(recipient), Some(amount)) = (
            decode_b58_32(&self.view.sender),
            decode_b58_32(&self.view.recipient),
            amount,
        ) else {
            return Ok(false);
        };
        if prepared.payer != payer {
            return Ok(false);
        }
        let message = match (&prepared.token, mint) {
            (None, None) => {
                let mut data = 2u32.to_le_bytes().to_vec();
                data.extend(amount.to_le_bytes());
                super::solana::compile_message(
                    &payer,
                    &[(payer, true), (recipient, true), ([0; 32], false)],
                    &[(2, vec![0, 1], data)],
                    &prepared.blockhash,
                )?
            }
            (Some(token), Some(mint))
                if token.mint == mint
                    && decimals == Some(u32::from(token.decimals))
                    && token.amount == amount =>
            {
                token.message(&payer, &recipient, &prepared.blockhash)?
            }
            _ => return Ok(false),
        };
        Ok(message == prepared.message)
    }

    /// The operation is exactly what the prepared payload does, and a
    /// payload only an operation builds carries one.
    fn validate_operation(&self) -> Result<(), SendError> {
        self.validate_litecoin_mweb()?;
        self.validate_monero()?;
        let altered = || SendError::invalid("The wallet operation was altered");
        let Some(operation) = &self.view.operation else {
            return match self.prepared {
                PreparedPayload::ZcashShielded(_)
                | PreparedPayload::LitecoinMweb(_)
                | PreparedPayload::XrpAccountDelete { .. }
                | PreparedPayload::StellarAccountMerge { .. }
                | PreparedPayload::NearDeleteKey(_)
                | PreparedPayload::SuiMerge(_)
                | PreparedPayload::SolanaAccountClosure(_)
                | PreparedPayload::XrpTrustSet(_)
                | PreparedPayload::StellarChangeTrust(_) => Err(altered()),
                // Staking builds a NEAR call too; anything else is an
                // operation's.
                PreparedPayload::NearFunctionCall(_) if self.view.staking.is_none() => {
                    Err(altered())
                }
                _ => Ok(()),
            };
        };
        if self.view.staking.is_some() {
            return Err(altered());
        }
        let (units, bound) = self.operation_fee(operation)?.ok_or_else(altered)?;
        let fee = NetworkFee::of_units(self.view.chain_id, units, bound);
        if self
            .view
            .review
            .network_fee
            .as_ref()
            .is_none_or(|reviewed| reviewed.amount != fee.amount || reviewed.bound != fee.bound)
        {
            return Err(altered());
        }
        Ok(())
    }

    /// Whether an account transfer is a Bitcoin one, signalling
    /// replace-by-fee on a network that takes Bitcoin's send options.
    fn replaces_on_bitcoin(&self, prepared: &super::account_utxo::PreparedAccountTransfer) -> bool {
        prepared.protocol == super::account_utxo::AccountProtocol::Bitcoin
            && self.view.chain_id.takes_utxo_send_options()
    }

    /// Whether an account transfer's outputs are the reviewed payments in
    /// order (the recipient's, each additional one's, the memo's), each
    /// silent payment's waiting for its key, then at most one output of
    /// change to the sender.
    fn pays_as_reviewed(
        &self,
        prepared: &super::account_utxo::PreparedAccountTransfer,
    ) -> Result<bool, SendError> {
        let chain = self.view.chain_id;
        let decimals = u32::from(chain.native_decimals());
        let mut payments = Vec::new();
        let mut silent_payments = Vec::new();
        let reviewed = std::iter::once((&self.view.recipient, &self.view.amount)).chain(
            self.view
                .additional_payments
                .iter()
                .map(|payment| (&payment.address, &payment.amount)),
        );
        for (address, amount) in reviewed {
            let (script, silent) = super::account_utxo::payment_script(chain, address)?;
            if let Some(address) = silent {
                silent_payments.push(super::account_utxo::SilentPaymentOutput {
                    output: payments.len(),
                    address,
                });
            }
            payments.push((
                script,
                crate::amount::decimal::to_units(amount, decimals)
                    .and_then(|units| u64::try_from(units).ok())
                    .ok_or_else(|| SendError::invalid("Invalid amount"))?,
            ));
        }
        if let Some(memo) = &self.view.memo {
            payments.push((super::bitcoin::op_return_script(chain, memo)?, 0));
        }
        let change = super::account_utxo::source_script(chain, &self.view.sender)?;
        Ok(prepared.outputs.starts_with(&payments)
            && prepared.silent_payments == silent_payments
            && match &prepared.outputs[payments.len().min(prepared.outputs.len())..] {
                [] => true,
                [(script, _)] => *script == change,
                _ => false,
            })
    }

    /// Whether an account transfer pays one output, the reviewed amount, to
    /// the sender's own address, the recipient, with nothing else reviewed.
    fn returns_to_sender(
        &self,
        prepared: &super::account_utxo::PreparedAccountTransfer,
    ) -> Result<bool, SendError> {
        let chain = self.view.chain_id;
        Ok(self.view.recipient == self.view.sender
            && self.view.memo.is_none()
            && self.view.additional_payments.is_empty()
            && matches!(prepared.outputs.as_slice(), [(script, value)]
                if *script == super::account_utxo::source_script(chain, &self.view.sender)?
                    && crate::amount::decimal::from_units(
                        u128::from(*value),
                        u32::from(chain.native_decimals()),
                    ) == self.view.amount))
    }

    /// What the prepared payload pays the network, in base units of the
    /// coin, and how — when it is exactly `operation` and nothing else.
    /// `None` when it is not.
    fn operation_fee(
        &self,
        operation: &WalletOperation,
    ) -> Result<Option<(u128, FeeBound)>, SendError> {
        use FeeBound::{AtMost, Exact};
        let fee = |exact: bool, units: u128, bound: FeeBound| exact.then_some((units, bound));
        Ok(match (operation, &self.prepared) {
            // `approve(spender, 0)` on its token, with no value: anything
            // else signed under its name would be another call. Its fee is
            // the call's ceiling.
            (
                WalletOperation::RevokeApproval { token, spender },
                PreparedPayload::Evm(prepared),
            ) => fee(
                prepared.to.eq_ignore_ascii_case(token)
                    && self.view.recipient.eq_ignore_ascii_case(token)
                    && prepared.value_wei == 0
                    && prepared.data == super::evm::encode_erc20_approve(spender, 0)?,
                prepared.maximum_fee_wei()?,
                AtMost,
            ),
            // Every transparent output moves to the wallet's own shielded
            // pool: no payment to anyone, the change is the amount.
            (
                WalletOperation::ShieldTransparent { amount },
                PreparedPayload::ZcashShielded(prepared),
            ) => fee(
                prepared.payments.is_empty()
                    && prepared.transparent_in_zat > 0
                    && prepared.shielded_in_zat == 0
                    && *amount == self.view.amount
                    && *amount
                        == crate::amount::decimal::from_units(u128::from(prepared.change_zat), 8),
                u128::from(prepared.fee_zat),
                Exact,
            ),
            // Transparent funds pegged into the wallet's own MWEB
            // address: the amount is what arrives there.
            (
                WalletOperation::ShieldTransparent { amount },
                PreparedPayload::LitecoinPegIn(prepared),
            ) => {
                let paid = prepared
                    .mweb_fee
                    .checked_add(prepared.canonical_fee)
                    .ok_or_else(|| SendError::invalid("The peg-in's fee overflows"))?;
                fee(*amount == self.view.amount, u128::from(paid), Exact)
            }
            // A payment out of MWEB funds carries no memo.
            (
                WalletOperation::ShieldedPayment { memo },
                PreparedPayload::LitecoinMweb(prepared),
            ) => fee(memo.is_none(), u128::from(prepared.fee), Exact),
            // The payments the proposal makes, from shielded notes alone:
            // the reviewed recipient's, amount and memo, then each further
            // one's, in order, and no other.
            (
                WalletOperation::ShieldedPayment { memo },
                PreparedPayload::ZcashShielded(prepared),
            ) => {
                let decimals = u32::from(self.view.chain_id.native_decimals());
                let reviewed = std::iter::once((&self.view.recipient, &self.view.amount, memo))
                    .chain(
                        self.view
                            .additional_payments
                            .iter()
                            .map(|payment| (&payment.address, &payment.amount, &payment.memo)),
                    );
                fee(
                    prepared.transparent_in_zat == 0
                        && self.view.memo.is_none()
                        && prepared.payments.len() == 1 + self.view.additional_payments.len()
                        && prepared.payments.iter().zip(reviewed).all(
                            |(paid, (address, amount, memo))| {
                                paid.address == *address
                                    && paid.memo == *memo
                                    && crate::amount::decimal::from_units(
                                        u128::from(paid.zatoshis),
                                        decimals,
                                    ) == *amount
                            },
                        ),
                    u128::from(prepared.fee_zat),
                    Exact,
                )
            }
            // The collection's `safeTransferFrom` of exactly this token
            // and quantity, from the wallet to the reviewed recipient,
            // with no value.
            (
                WalletOperation::TransferNft {
                    contract,
                    standard,
                    token_id,
                    quantity,
                    ..
                },
                PreparedPayload::Evm(prepared),
            ) => fee(
                prepared.to.eq_ignore_ascii_case(contract)
                    && self.view.asset.eq_ignore_ascii_case(contract)
                    && self.view.amount == *quantity
                    && prepared.value_wei == 0
                    && prepared.data
                        == super::evm::encode_nft_transfer(
                            *standard,
                            &self.view.sender,
                            &self.view.recipient,
                            token_id,
                            quantity,
                        )?,
                prepared.maximum_fee_wei()?,
                AtMost,
            ),
            // The token, and only it, paid to the reviewed recipient
            // first, with no staking or message riding along.
            (
                WalletOperation::TransferNft {
                    contract,
                    token_id,
                    quantity,
                    ..
                },
                PreparedPayload::Cardano(prepared),
            ) => {
                let asset = crate::registry::cardano_asset::CardanoAssetId::new(contract, token_id)
                    .map_err(|_| SendError::invalid("The wallet operation was altered"))?
                    .identifier();
                fee(
                    prepared.staking.is_none()
                        && prepared.message.is_empty()
                        && self.view.asset == asset
                        && self.view.amount == *quantity
                        && prepared.outputs.first().is_some_and(|output| {
                            output.address == self.view.recipient
                                && matches!(output.assets.as_slice(), [sent]
                                    if sent.asset == asset
                                        && sent.quantity.to_string() == *quantity)
                        }),
                    u128::from(prepared.fee),
                    Exact,
                )
            }
            // The output holding the inscription spent first and paid
            // whole to the reviewed recipient first, so every satoshi of
            // it, the inscribed one included, lands there; then at most
            // change to the sender.
            (
                WalletOperation::TransferNft {
                    contract,
                    standard: crate::registry::NftStandard::Ordinals,
                    token_id,
                    quantity,
                    collection,
                },
                PreparedPayload::AccountTransfer(prepared),
            ) => {
                let chain = self.view.chain_id;
                let (script, silent) =
                    super::account_utxo::payment_script(chain, &self.view.recipient)?;
                let change = super::account_utxo::source_script(chain, &self.view.sender)?;
                fee(
                    chain.carries_ordinals()
                        && prepared.protocol == super::account_utxo::AccountProtocol::Bitcoin
                        && crate::api::unisat_open_api::inscription_id(contract).as_ref()
                            == Some(contract)
                        && token_id.parse::<i64>().is_ok()
                        && collection.is_empty()
                        && *quantity == "1"
                        && self.view.amount == "1"
                        && self.view.asset == *contract
                        && self.view.memo.is_none()
                        && self.view.additional_payments.is_empty()
                        && prepared.silent_payments
                            == silent
                                .map(|address| super::account_utxo::SilentPaymentOutput {
                                    output: 0,
                                    address,
                                })
                                .into_iter()
                                .collect::<Vec<_>>()
                        && match (prepared.inputs.first(), prepared.outputs.as_slice()) {
                            (Some(first), [(paid, value), rest @ ..]) => {
                                *paid == script
                                    && *value == first.utxo.value
                                    && match rest {
                                        [] => true,
                                        [(script, _)] => *script == change,
                                        _ => false,
                                    }
                            }
                            _ => false,
                        },
                    u128::from(prepared.fee),
                    Exact,
                )
            }
            (
                WalletOperation::CloseAccount { destination, .. },
                PreparedPayload::XrpAccountDelete {
                    fee_drops: paid, ..
                }
                | PreparedPayload::StellarAccountMerge {
                    fee_stroops: paid, ..
                },
            ) => fee(
                self.view.recipient == *destination,
                u128::from(*paid),
                Exact,
            ),
            (
                WalletOperation::CloseTokenAccounts { accounts, .. },
                PreparedPayload::SolanaAccountClosure(prepared),
            ) => match prepared.transaction.network_fee {
                Some(paid) => fee(
                    self.view.recipient == self.view.sender
                        && prepared
                            .accounts
                            .iter()
                            .map(|(account, _)| account)
                            .eq(accounts.iter())
                        && prepared.is_exact(&self.view.sender),
                    u128::from(paid),
                    Exact,
                ),
                None => None,
            },
            // The gas budget is the most the merge costs; a merge often
            // refunds more storage than it spends.
            (
                WalletOperation::MergeCoins { coin_type, objects },
                PreparedPayload::SuiMerge(prepared),
            ) => fee(
                self.view.recipient == self.view.sender
                    && prepared.coin_type == *coin_type
                    && prepared.object_count() as u64 == *objects
                    && prepared.is_exact(&self.view.sender),
                u128::from(prepared.transaction.gas_budget),
                AtMost,
            ),
            // The line it names and nothing else, set to the largest
            // limit or removed: the account changes its own line.
            (
                WalletOperation::TrustAsset { asset, .. }
                | WalletOperation::RemoveTrustLine { asset, .. },
                PreparedPayload::XrpTrustSet(prepared),
            ) => {
                let removes = matches!(operation, WalletOperation::RemoveTrustLine { .. });
                fee(
                    self.view.recipient == self.view.sender
                        && prepared.asset == *asset
                        && prepared.removes() == removes
                        && (removes
                            || prepared.limit
                                == crate::registry::xrpl_amount::IouValue::parse(
                                    super::xrp_issued::MAX_TRUST_LIMIT,
                                )
                                .expect("the largest limit")
                                .to_decimal()),
                    u128::from(prepared.fee_drops),
                    Exact,
                )
            }
            (
                WalletOperation::TrustAsset { asset, .. }
                | WalletOperation::RemoveTrustLine { asset, .. },
                PreparedPayload::StellarChangeTrust(prepared),
            ) => {
                let removes = matches!(operation, WalletOperation::RemoveTrustLine { .. });
                fee(
                    self.view.recipient == self.view.sender
                        && prepared.asset == *asset
                        && prepared.removes() == removes
                        && (removes || prepared.limit_stroops == super::stellar::MAX_TRUST_LIMIT),
                    u128::from(prepared.fee_stroops),
                    Exact,
                )
            }
            // A speed-up's outputs are its reviewed payments; a cancel's
            // one output returns the rest to the wallet.
            (
                WalletOperation::ReplaceTransaction { replaced, cancel },
                PreparedPayload::AccountTransfer(prepared),
            ) => fee(
                self.replaces_on_bitcoin(prepared)
                    && is_txid(replaced)
                    && if *cancel {
                        self.returns_to_sender(prepared)?
                    } else {
                        self.pays_as_reviewed(prepared)?
                    },
                u128::from(prepared.fee),
                Exact,
            ),
            // The parent's output first, and everything back to the wallet.
            (
                WalletOperation::ChildPaysForParent {
                    parent,
                    vout,
                    package_fee_rate,
                },
                PreparedPayload::AccountTransfer(prepared),
            ) => fee(
                self.replaces_on_bitcoin(prepared)
                    && is_txid(parent)
                    && crate::amount::decimal::canonical(package_fee_rate).as_ref()
                        == Some(package_fee_rate)
                    && prepared.inputs.first().is_some_and(|input| {
                        input.utxo.txid.to_string() == *parent && input.utxo.vout == *vout
                    })
                    && self.returns_to_sender(prepared)?,
                u128::from(prepared.fee),
                Exact,
            ),
            // A NEAR call's fee is the gas it may burn at most.
            (
                WalletOperation::DeleteAccessKey { public_key, .. },
                PreparedPayload::NearDeleteKey(prepared),
            ) => fee(
                self.view.recipient == self.view.sender
                    && prepared.signer == self.view.sender
                    && *public_key
                        == format!(
                            "ed25519:{}",
                            bs58::encode(prepared.deleted_key).into_string()
                        ),
                prepared.fee_budget,
                AtMost,
            ),
            // The account unregistering itself from the token it names,
            // with no `force` and the one yoctoNEAR; the deposit returns
            // to it.
            (
                WalletOperation::RefundTokenStorage { contract, refund },
                PreparedPayload::NearFunctionCall(prepared),
            ) => fee(
                self.view.recipient == self.view.sender
                    && prepared.is_storage_unregister(&self.view.sender, contract)
                    && self.view.amount == *refund,
                prepared.fee_budget,
                AtMost,
            ),
            _ => None,
        })
    }
}

/// Whether `text` is a transaction id as core writes one: 64 lowercase hex
/// digits.
fn is_txid(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
#[path = "tests/stages.rs"]
mod tests;
