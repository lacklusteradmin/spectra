//! Monero's proofs, made from a wallet and checked against a daemon as
//! monero-wallet-cli makes and checks them, and the key images a view-only
//! wallet imports from the wallet that holds its spend key.
use super::*;
use crate::api::monero_daemon_rpc::{self as rpc, Daemon};
use crate::send::monero_local::{self, LocalWallet};
use crate::send::monero_proof as proof;
use ::monero_wallet::{
    WalletOutput,
    address::{MoneroAddress, SubaddressIndex},
    transaction::{Input, Pruned, Transaction},
};
use curve25519_dalek::{constants::ED25519_BASEPOINT_TABLE, scalar::Scalar};
use zeroize::Zeroizing;

/// What a payment proof shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct MoneroPaymentCheck {
    /// Whether the proof's signature holds for the transaction, address
    /// and message.
    pub good: bool,
    /// What the address received in the transaction, an exact decimal of
    /// XMR; 0 when the proof is not good.
    pub received: String,
    pub in_pool: bool,
    /// Blocks on top of the transaction's, its own counted; 0 in the pool.
    pub confirmations: u64,
}

/// What a reserve proof shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct MoneroReserveCheck {
    pub good: bool,
    /// What the proof's outputs hold, an exact decimal of XMR.
    pub total: String,
    /// What of that has since been spent, in a block or the daemon's pool.
    pub spent: String,
}

/// The least a reserve proof shows one account holds.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MoneroReserve {
    pub account: u32,
    /// An exact decimal of XMR.
    pub amount: String,
}

/// What a key image file gave a view-only wallet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct MoneroKeyImageImport {
    /// The file's key images.
    pub in_file: u32,
    /// Those that belong to an output the wallet has found.
    pub matched: u32,
}

/// A transaction ID: 32 bytes in hex.
fn transaction_id(text: &str) -> Result<[u8; 32], SpectraBridgeError> {
    hex::decode(text.trim())
        .ok()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .ok_or_else(|| SpectraBridgeError::invalid("Not a Monero transaction ID"))
}

fn xmr(chain: Chain, piconeros: u64) -> String {
    crate::amount::decimal::from_units(u128::from(piconeros), u32::from(chain.native_decimals()))
}

fn output(encoded: &str) -> Result<WalletOutput, SpectraBridgeError> {
    WalletOutput::read(&mut hex::decode(encoded)?.as_slice()).map_err(SpectraBridgeError::failure)
}

/// `Hs("SubAddr\0" ‖ a ‖ account ‖ address)`, what a subaddress adds to the
/// spend key; zero for the primary address.
fn subaddress_secret(view: &[u8; 32], index: (u32, u32)) -> Scalar {
    if index == (0, 0) {
        return Scalar::ZERO;
    }
    let mut data = b"SubAddr\0".to_vec();
    data.extend(view);
    data.extend(index.0.to_le_bytes());
    data.extend(index.1.to_le_bytes());
    Scalar::from_bytes_mod_order(::monero_wallet::primitives::keccak256(data))
}

fn subaddress_index(output: &WalletOutput) -> (u32, u32) {
    output
        .subaddress()
        .map_or((0, 0), |index| (index.account(), index.address()))
}

/// A wallet's keys: its view keys, and its spend key where it holds one.
struct Keys {
    view: crate::derivation::monero::ViewKeys,
    spend: Option<Zeroizing<Scalar>>,
}

impl Keys {
    fn view_scalar(&self) -> Result<Zeroizing<Scalar>, SpectraBridgeError> {
        Option::<Scalar>::from(Scalar::from_canonical_bytes(*self.view.view))
            .map(Zeroizing::new)
            .ok_or_else(|| SpectraBridgeError::failure("Invalid Monero view key"))
    }

    fn spend(&self) -> Result<&Scalar, SpectraBridgeError> {
        self.spend.as_deref().ok_or_else(|| {
            SpectraBridgeError::invalid("A view-only Monero wallet cannot make this proof")
        })
    }

    /// Whether `address` is one of the wallet's: its primary address (or an
    /// integrated one) or a subaddress, whose view key is `a` times its
    /// spend key.
    fn owns(&self, address: &MoneroAddress) -> Result<bool, SpectraBridgeError> {
        let view = self.view_scalar()?;
        let spend = address.spend().compress().to_bytes();
        Ok(spend == self.view.address.spend().compress().to_bytes()
            || (address.is_subaddress()
                && (*view * address.spend().into()).compress().to_bytes()
                    == address.view().compress().to_bytes()))
    }

    /// The spend secret of subaddress `index`, checked against the
    /// subaddress the view pair derives.
    fn subaddress_spend(&self, index: (u32, u32)) -> Result<Zeroizing<Scalar>, SpectraBridgeError> {
        let secret = Zeroizing::new(self.spend()? + subaddress_secret(&self.view.view, index));
        let expected = match SubaddressIndex::new(index.0, index.1) {
            Some(index) => self
                .view
                .pair()?
                .subaddress(self.view.address.network(), index)
                .spend(),
            None => self.view.address.spend(),
        };
        if (&*secret * ED25519_BASEPOINT_TABLE).compress().to_bytes()
            != expected.compress().to_bytes()
        {
            return Err(SpectraBridgeError::failure(
                "The Monero subaddress key does not match the wallet",
            ));
        }
        Ok(secret)
    }

    /// The one-time secret of `output`, checked against its key.
    fn output_secret(
        &self,
        output: &WalletOutput,
    ) -> Result<Zeroizing<Scalar>, SpectraBridgeError> {
        let secret = Zeroizing::new(self.spend()? + output.key_offset().into());
        if (&*secret * ED25519_BASEPOINT_TABLE).compress().to_bytes()
            != output.key().compress().to_bytes()
        {
            return Err(SpectraBridgeError::failure(
                "The Monero output key does not match the wallet",
            ));
        }
        Ok(secret)
    }
}

impl WalletService {
    /// The wallet's keys: its spend key only when `password` unseals it, a
    /// view-only wallet never.
    async fn monero_keys(
        &self,
        wallet_id: &str,
        password: Option<&str>,
        with_spend: bool,
    ) -> Result<(Chain, Keys), SpectraBridgeError> {
        let wallet = self.stored_wallet(wallet_id).await?;
        let chain = wallet.chain_id;
        crate::derivation::monero::address_network(chain)?;
        let address = wallet
            .address_on(chain)
            .ok_or_else(|| SpectraBridgeError::failure("Monero wallet has no address"))?
            .to_string();
        let keys = if with_spend {
            if wallet.is_watch_only() {
                return Err(SpectraBridgeError::invalid(
                    "A view-only Monero wallet cannot make this proof",
                ));
            }
            let signer = self
                .resolve_send_identity(chain, wallet_id, password)
                .await?;
            let scan = monero_local::ScanKeys::signing(chain, &signer.private_key_hex)?;
            Keys {
                view: scan.view,
                spend: scan.spend.map(|spend| Zeroizing::new((*spend).into())),
            }
        } else {
            Keys {
                view: self
                    .monero_view_keys(wallet_id, chain, &address)?
                    .ok_or_else(|| SpectraBridgeError::failure("Monero view key missing"))?,
                spend: None,
            }
        };
        if keys.view.address.to_string() != address {
            return Err(SpectraBridgeError::failure(
                "Monero keys do not belong to the wallet's address",
            ));
        }
        Ok((chain, keys))
    }

    async fn proof_daemon(&self, chain: Chain) -> Result<Daemon, SpectraBridgeError> {
        Ok(rpc::daemon(
            &self
                .monero_endpoint(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .await?)
    }

    async fn one_transaction(
        daemon: &Daemon,
        txid: &[u8; 32],
    ) -> Result<(Transaction<Pruned>, Option<u64>), SpectraBridgeError> {
        rpc::placed_transactions(daemon, &[*txid])
            .await?
            .pop()
            .ok_or_else(|| SpectraBridgeError::failure("The daemon does not know this transaction"))
    }

    /// Each input's ring as its members' keys, with its key image; refused
    /// for an input from before RingCT.
    async fn input_rings(
        daemon: &Daemon,
        tx: &Transaction<Pruned>,
    ) -> Result<Vec<(Vec<[u8; 32]>, [u8; 32])>, SpectraBridgeError> {
        if tx.prefix().inputs.iter().any(|input| {
            matches!(
                input,
                Input::ToKey {
                    amount: Some(_),
                    ..
                }
            )
        }) {
            return Err(SpectraBridgeError::invalid(
                "Spend proofs of Monero spent before RingCT are not supported",
            ));
        }
        let mut rings = Vec::new();
        for (indexes, image) in proof::rings(tx.prefix()) {
            rings.push((rpc::ring_keys(daemon, &indexes).await?, image));
        }
        if rings.is_empty() {
            return Err(SpectraBridgeError::invalid(
                "This transaction spends no outputs",
            ));
        }
        Ok(rings)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// A proof that the transaction `txid` paid `address`, as
    /// monero-wallet-cli's `get_tx_proof` makes it: to one of the wallet's
    /// own addresses an `InProofV2`, signed with the view key; to anyone
    /// else's an `OutProofV2`, signed with the transaction keys of a send
    /// this device signed. Refused when the transaction paid the address
    /// nothing.
    pub async fn monero_transaction_proof(
        &self,
        wallet_id: String,
        txid: String,
        address: String,
        message: String,
    ) -> Result<String, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let (chain, keys) = this.monero_keys(&wallet_id, None, false).await?;
            let txid_bytes = transaction_id(&txid)?;
            let network = crate::derivation::monero::address_network(chain)?;
            let address = MoneroAddress::from_str(network, address.trim()).map_err(|_| {
                SpectraBridgeError::refused(
                    "Not a %@ address: %@",
                    [chain.chain_display_name(), address.trim()],
                )
            })?;
            // A payment to another address is proved with the transaction's
            // keys, which only a transaction this device signed holds.
            let signed = if keys.owns(&address)? {
                None
            } else {
                Some(this.signed_monero(&wallet_id, chain, &txid).await?.ok_or_else(|| {
                    SpectraBridgeError::invalid(
                        "Only a transaction this device signed proves a payment to another address",
                    )
                })?)
            };
            let daemon = this.proof_daemon(chain).await?;
            let (tx, _) = Self::one_transaction(&daemon, &txid_bytes).await?;
            let base = match &tx {
                Transaction::V2 {
                    proofs: Some(proofs),
                    ..
                } => Some(&proofs.base),
                _ => None,
            };
            let Some(signed) = signed else {
                let view = keys.view_scalar()?;
                return Ok(proof::in_proof(
                    &txid_bytes,
                    tx.prefix(),
                    base,
                    &address,
                    &message,
                    &view,
                )?);
            };
            let (tx_key, additional) = (signed.tx_key, signed.additional);
            let tx_key = Option::<Scalar>::from(Scalar::from_canonical_bytes(*tx_key))
                .map(Zeroizing::new)
                .ok_or_else(|| SpectraBridgeError::failure("Invalid Monero transaction key"))?;
            let additional = additional
                .iter()
                .map(|key| {
                    Option::<Scalar>::from(Scalar::from_canonical_bytes(**key))
                        .map(Zeroizing::new)
                        .ok_or_else(|| {
                            SpectraBridgeError::failure("Invalid Monero transaction key")
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(proof::out_proof(
                &txid_bytes,
                tx.prefix(),
                base,
                &address,
                &message,
                &tx_key,
                &additional,
            )?)
        })
        .await
    }

    /// Check a payment proof (`OutProofV1`/`V2` or `InProofV1`/`V2`) of
    /// what the transaction `txid` paid `address`, as monero-wallet-cli's
    /// `check_tx_proof` does, against the chain's daemon.
    pub async fn check_monero_transaction_proof(
        &self,
        chain: Chain,
        txid: String,
        address: String,
        message: String,
        signature: String,
    ) -> Result<MoneroPaymentCheck, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let network = crate::derivation::monero::address_network(chain)?;
            let txid_bytes = transaction_id(&txid)?;
            let address = MoneroAddress::from_str(network, address.trim()).map_err(|_| {
                SpectraBridgeError::refused(
                    "Not a %@ address: %@",
                    [chain.chain_display_name(), address.trim()],
                )
            })?;
            let signature = proof::PaymentProof::decode(&signature)
                .ok_or_else(|| SpectraBridgeError::invalid("Not a Monero payment proof"))?;
            let daemon = this.proof_daemon(chain).await?;
            let (tx, height) = Self::one_transaction(&daemon, &txid_bytes).await?;
            let base = match &tx {
                Transaction::V2 {
                    proofs: Some(proofs),
                    ..
                } => Some(&proofs.base),
                _ => None,
            };
            let received = proof::check_payment_proof(
                &txid_bytes,
                tx.prefix(),
                base,
                &address,
                &message,
                &signature,
            )?;
            let confirmations = match height {
                Some(height) => rpc::chain_height(&daemon).await?.saturating_sub(height),
                None => 0,
            };
            Ok(MoneroPaymentCheck {
                good: received.is_some(),
                received: xmr(chain, received.unwrap_or(0)),
                in_pool: height.is_none(),
                confirmations,
            })
        })
        .await
    }

    /// A proof that the wallet spent the transaction `txid`'s inputs, as
    /// monero-wallet-cli's `get_spend_proof` makes it: a ring signature of
    /// each input over its ring. It needs the spend key, so the wallet's
    /// password where it has one; refused for a transaction with an input
    /// that is not the wallet's.
    pub async fn monero_spend_proof(
        &self,
        wallet_id: String,
        txid: String,
        message: String,
        password: Option<String>,
    ) -> Result<String, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let password = password.map(Zeroizing::new);
            let (chain, keys) = this
                .monero_keys(&wallet_id, password.as_ref().map(|p| p.as_str()), true)
                .await?;
            let txid_bytes = transaction_id(&txid)?;
            let (_, wallet, _) = this.load_monero(&wallet_id).await?;
            let daemon = this.proof_daemon(chain).await?;
            let (tx, _) = Self::one_transaction(&daemon, &txid_bytes).await?;
            let mut inputs = Vec::new();
            for (ring, image) in Self::input_rings(&daemon, &tx).await? {
                let held = wallet
                    .outputs
                    .iter()
                    .find(|o| o.key_image.as_deref() == Some(hex::encode(image).as_str()))
                    .ok_or_else(|| {
                        SpectraBridgeError::invalid(
                            "This wallet did not spend this transaction's inputs",
                        )
                    })?;
                let held = output(&held.encoded)?;
                let secret = keys.output_secret(&held)?;
                let key = held.key().compress().to_bytes();
                if proof::key_image(&key, &secret) != image {
                    return Err(SpectraBridgeError::failure(
                        "The Monero key image does not match the wallet",
                    ));
                }
                let index = ring
                    .iter()
                    .position(|member| *member == key)
                    .ok_or_else(|| {
                        SpectraBridgeError::failure("The spent output is not in its ring")
                    })?;
                inputs.push(proof::SignedInput {
                    ring,
                    key_image: image,
                    index,
                    secret,
                });
            }
            Ok(proof::spend_proof(&txid_bytes, &message, &inputs)?)
        })
        .await
    }

    /// Check a `SpendProofV1` of the transaction `txid`, as
    /// monero-wallet-cli's `check_spend_proof` does.
    pub async fn check_monero_spend_proof(
        &self,
        chain: Chain,
        txid: String,
        message: String,
        signature: String,
    ) -> Result<bool, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            crate::derivation::monero::address_network(chain)?;
            let txid_bytes = transaction_id(&txid)?;
            if !signature.trim().starts_with("SpendProofV1") {
                return Err(SpectraBridgeError::invalid("Not a Monero spend proof"));
            }
            let daemon = this.proof_daemon(chain).await?;
            let (tx, _) = Self::one_transaction(&daemon, &txid_bytes).await?;
            let rings = Self::input_rings(&daemon, &tx).await?;
            Ok(proof::check_spend_proof(
                &txid_bytes,
                &message,
                &rings,
                &signature,
            ))
        })
        .await
    }

    /// A proof of what the wallet holds unspent, as monero-wallet-cli's
    /// `get_reserve_proof` makes it: of every output when `reserve` is
    /// `None`, else of the fewest of one account's largest outputs that
    /// hold its amount. It needs the spend key.
    pub async fn monero_reserve_proof(
        &self,
        wallet_id: String,
        reserve: Option<MoneroReserve>,
        message: String,
        password: Option<String>,
    ) -> Result<String, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let password = password.map(Zeroizing::new);
            let (chain, keys) = this
                .monero_keys(&wallet_id, password.as_ref().map(|p| p.as_str()), true)
                .await?;
            let (_, wallet, _) = this.load_monero(&wallet_id).await?;
            let minimum = reserve
                .map(|reserve| {
                    let amount = u64::try_from(crate::amount::input::parse_raw_amount(
                        &reserve.amount,
                        u32::from(chain.native_decimals()),
                    )?)
                    .map_err(|_| SpectraBridgeError::invalid("Amount exceeds protocol range"))?;
                    Ok::<_, SpectraBridgeError>((reserve.account, amount))
                })
                .transpose()?;
            let selected = reserve_outputs(&wallet, minimum)?;
            let hashes: Vec<[u8; 32]> = selected.iter().map(|o| o.transaction()).collect();
            let daemon = this.proof_daemon(chain).await?;
            let transactions = rpc::placed_transactions(&daemon, &hashes).await?;
            let view = keys.view_scalar()?;
            let mut outputs = Vec::with_capacity(selected.len());
            let mut indexes = std::collections::BTreeSet::from([(0, 0)]);
            for (held, (tx, _)) in selected.iter().zip(&transactions) {
                let index = subaddress_index(held);
                indexes.insert(index);
                let receiver = (&*keys.subaddress_spend(index)? * ED25519_BASEPOINT_TABLE)
                    .compress()
                    .to_bytes();
                let tx_key = deriving_key(tx, held, &view, &receiver)?;
                let secret = keys.output_secret(held)?;
                let key = held.key().compress().to_bytes();
                outputs.push(proof::ReserveOutput {
                    txid: held.transaction(),
                    index: held.index_in_transaction(),
                    key,
                    tx_key,
                    key_image: proof::key_image(&key, &secret),
                    secret,
                });
            }
            let spend_secrets = indexes
                .into_iter()
                .map(|index| keys.subaddress_spend(index))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(proof::reserve_proof(
                &keys.view.address,
                &view,
                &message,
                &outputs,
                &spend_secrets,
            )?)
        })
        .await
    }

    /// Check a `ReserveProofV1`/`V2` that `address` holds funds, as
    /// monero-wallet-cli's `check_reserve_proof` does: what its outputs
    /// hold, and what of it the daemon has seen spent.
    pub async fn check_monero_reserve_proof(
        &self,
        chain: Chain,
        address: String,
        message: String,
        signature: String,
    ) -> Result<MoneroReserveCheck, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let network = crate::derivation::monero::address_network(chain)?;
            let address = MoneroAddress::from_str(network, address.trim()).map_err(|_| {
                SpectraBridgeError::refused(
                    "Not a %@ address: %@",
                    [chain.chain_display_name(), address.trim()],
                )
            })?;
            let signature = proof::ReserveProof::decode(&signature)
                .ok_or_else(|| SpectraBridgeError::invalid("Not a Monero reserve proof"))?;
            proof::check_reserve_entries(&address, &signature)?;
            let daemon = this.proof_daemon(chain).await?;
            let hashes: Vec<[u8; 32]> = signature.entries.iter().map(|e| e.txid).collect();
            let transactions = rpc::placed_transactions(&daemon, &hashes).await?;
            let images: Vec<[u8; 32]> = signature.entries.iter().map(|e| e.key_image).collect();
            let spent = rpc::key_images_spent(&daemon, &images).await?;
            let outputs: Vec<proof::ReservedOutput<'_>> = transactions
                .iter()
                .zip(&spent)
                .map(|((tx, height), spent)| proof::ReservedOutput {
                    prefix: tx.prefix(),
                    base: match tx {
                        Transaction::V2 {
                            proofs: Some(proofs),
                            ..
                        } => Some(&proofs.base),
                        _ => None,
                    },
                    in_pool: height.is_none(),
                    spent: *spent,
                })
                .collect();
            let checked = proof::check_reserve_proof(&address, &message, &signature, &outputs)?;
            let (total, spent) = checked.unwrap_or((0, 0));
            Ok(MoneroReserveCheck {
                good: checked.is_some(),
                total: xmr(chain, total),
                spent: xmr(chain, spent),
            })
        })
        .await
    }

    /// Import a key image file (monero-wallet-cli's `export_key_images`)
    /// into a view-only wallet, which then sees what it spends. The file
    /// must come from the wallet with the same keys; each key image is
    /// checked against the output it signs for. The scan starts again from
    /// the restore height so the spends of those outputs are found.
    pub async fn import_monero_key_images(
        &self,
        wallet_id: String,
        file: Vec<u8>,
    ) -> Result<MoneroKeyImageImport, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let stored = this.stored_wallet(&wallet_id).await?;
            if !stored.is_watch_only() {
                return Err(SpectraBridgeError::invalid(
                    "A Monero wallet with its spend key finds its own key images",
                ));
            }
            let (chain, keys) = this.monero_keys(&wallet_id, None, false).await?;
            let view = keys.view_scalar()?;
            let file = proof::read_key_images(&file, &view)?;
            if file.spend != keys.view.address.spend().compress().to_bytes()
                || file.view != keys.view.address.view().compress().to_bytes()
            {
                return Err(SpectraBridgeError::invalid(
                    "These key images belong to another wallet",
                ));
            }
            let address = keys.view.address.to_string();
            let _guard = this.lock_sender(chain, &address).await?;
            let (revision, mut wallet, key) = this.load_monero(&wallet_id).await?;
            let matched = match_key_images(&mut wallet, &file)?;
            wallet.reset();
            this.save_monero(Some(revision), &wallet, &key).await?;
            Ok(MoneroKeyImageImport {
                in_file: u32::try_from(file.images.len()).unwrap_or(u32::MAX),
                matched,
            })
        })
        .await
    }
}

/// The outputs a reserve proof covers: the wallet's unspent ones, as
/// [`reserve_selection`] picks them.
fn reserve_outputs(
    wallet: &LocalWallet,
    minimum: Option<(u32, u64)>,
) -> Result<Vec<WalletOutput>, SpectraBridgeError> {
    let mut unspent = wallet
        .outputs
        .iter()
        .filter(|o| !o.spent && o.key_image.is_some())
        .map(|o| output(&o.encoded).map(Some))
        .collect::<Result<Vec<_>, _>>()?;
    let held: Vec<(u32, u64)> = unspent
        .iter()
        .flatten()
        .map(|o| (subaddress_index(o).0, o.commitment().amount))
        .collect();
    Ok(reserve_selection(&held, minimum)?
        .into_iter()
        .filter_map(|index| unspent[index].take())
        .collect())
}

/// Which of the outputs, each an account and an amount, a reserve proof
/// covers, as wallet2's `get_reserve_proof` picks them: all of them, or for
/// `(account, amount)` the fewest of the account's largest that hold the
/// amount.
fn reserve_selection(
    outputs: &[(u32, u64)],
    minimum: Option<(u32, u64)>,
) -> Result<Vec<usize>, SpectraBridgeError> {
    if outputs.iter().all(|(_, amount)| *amount == 0) {
        return Err(SpectraBridgeError::invalid(
            "This wallet holds nothing to prove",
        ));
    }
    let Some((account, minimum)) = minimum else {
        return Ok((0..outputs.len()).collect());
    };
    if minimum == 0 {
        return Err(SpectraBridgeError::invalid(
            "The amount to prove must be more than 0",
        ));
    }
    let amount = |index: usize| outputs[index].1;
    let mut selected: Vec<usize> = (0..outputs.len())
        .filter(|index| outputs[*index].0 == account)
        .collect();
    if selected
        .iter()
        .map(|index| u128::from(amount(*index)))
        .sum::<u128>()
        < u128::from(minimum)
    {
        return Err(SpectraBridgeError::invalid(
            "This account holds less than the amount to prove",
        ));
    }
    selected.sort_by_key(|index| std::cmp::Reverse(amount(*index)));
    while selected.len() >= 2 && amount(selected[1]) >= minimum {
        selected.remove(0);
    }
    let mut total = 0u128;
    let count = selected
        .iter()
        .take_while(|index| {
            let short = total < u128::from(minimum);
            total += u128::from(amount(**index));
            short
        })
        .count();
    selected.truncate(count);
    Ok(selected)
}

/// The transaction key, torsion cleared, that derived `output` for the
/// subaddress spend key `receiver`: a main key, else the output's
/// additional key.
fn deriving_key(
    tx: &Transaction<Pruned>,
    output: &WalletOutput,
    view: &Scalar,
    receiver: &[u8; 32],
) -> Result<[u8; 32], SpectraBridgeError> {
    let keys = proof::TransactionKeys::of(tx.prefix())?;
    let index = output.index_in_transaction();
    let key: curve25519_dalek::EdwardsPoint = output.key().into();
    let candidates = keys.main.iter().chain(
        keys.additional
            .get(usize::try_from(index).unwrap_or(usize::MAX)),
    );
    for candidate in candidates {
        let Some(point) = curve25519_dalek::edwards::CompressedEdwardsY(*candidate).decompress()
        else {
            continue;
        };
        let cleared = proof::clear_torsion(point);
        let derivation = (view * cleared).mul_by_cofactor();
        let shared = proof::output_shared_secret(&derivation, index);
        let derived: curve25519_dalek::EdwardsPoint = key - &shared * ED25519_BASEPOINT_TABLE;
        if derived.compress().to_bytes() == *receiver {
            return Ok(cleared.compress().to_bytes());
        }
    }
    Err(SpectraBridgeError::failure(
        "No transaction key derives this Monero output",
    ))
}

/// Give each output of `wallet` the key image the file signs for it, and
/// count those found: record `n` belongs to output `offset + n` in the
/// exporting wallet's order, which is the scan's unless the two wallets
/// started at different heights; a record that does not sign for that
/// output is matched against the others.
fn match_key_images(
    wallet: &mut LocalWallet,
    file: &proof::SignedKeyImages,
) -> Result<u32, SpectraBridgeError> {
    let keys = wallet
        .outputs
        .iter()
        .map(|o| output(&o.encoded).map(|o| o.key().compress().to_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut matched = 0u32;
    let mut taken = vec![false; keys.len()];
    for (n, (image, sig)) in file.images.iter().enumerate() {
        let hint = usize::try_from(file.offset)
            .unwrap_or(usize::MAX)
            .saturating_add(n);
        let signs = |i: usize| !taken[i] && proof::key_image_signed(&keys[i], image, sig);
        let found = if hint < keys.len() && signs(hint) {
            Some(hint)
        } else {
            (0..keys.len()).find(|&i| signs(i))
        };
        if let Some(i) = found {
            taken[i] = true;
            wallet
                .imported_key_images
                .insert(hex::encode(keys[i]), hex::encode(image));
            matched += 1;
        }
    }
    Ok(matched)
}

#[cfg(test)]
#[path = "tests/monero_proofs.rs"]
mod tests;
