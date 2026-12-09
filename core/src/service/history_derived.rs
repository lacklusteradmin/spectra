//! Views of the transaction store, derived where the store is.

use crate::error::SpectraBridgeError;
use crate::service::WalletService;
use crate::store::wallet_domain::{TransactionKind, TransactionStatus};

impl WalletService {
    /// The pending sends a caller may replace by resubmitting their nonce,
    /// newest first. Every EVM chain replaces the way Ethereum does: the
    /// family is the registry's.
    pub async fn replaceable_sends(&self) -> Result<Vec<ReplaceableSend>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            Ok(this.transaction_snapshot().await?.replaceable)
        })
        .await
    }
}

/// A pending send that can still be replaced on its chain.
///
/// `can_speed_up` is the part a front end must not decide for itself. On an
/// EVM chain a replacement re-signs the *same* transfer at the same nonce,
/// and only a native transfer can be rebuilt from a stored record — a token
/// transfer's contract is not in it. Cancelling needs none of that: it is a
/// zero-value self-transfer at the same nonce, so it is offered for every
/// row here. On Bitcoin a send of the coin Spectra built and signed is
/// replaced from its reviewed transaction (`build_bitcoin_replacement`):
/// sped up, or cancelled, and a cancel only cancelled again.
#[derive(Debug, Clone, PartialEq, serde::Serialize, uniffi::Record)]
pub struct ReplaceableSend {
    pub transaction_id: String,
    pub wallet_id: String,
    /// The catalog id of the chain the pending send is on — the chain the
    /// replacement must be signed for, not whichever one the composer shows.
    pub chain_id: crate::registry::Chain,
    pub symbol: String,
    pub to_address: String,
    /// Exact decimal.
    pub amount: String,
    pub transaction_hash: String,
    /// The nonce as recorded. A replacement still reads the live one from the
    /// chain by hash; this is what a caller can say while that is in flight.
    pub recorded_nonce: Option<i64>,
    pub can_speed_up: bool,
    /// What the pending transaction pays per virtual byte, in sat/vB, on
    /// Bitcoin: a replacement pays a higher rate.
    #[uniffi(default = None)]
    pub fee_rate: Option<String>,
}

/// The rule: a send still pending, with a hash, belonging to a wallet; on
/// an EVM chain, whose nonce the hash finds; on Bitcoin, a payment Spectra
/// signed as `artifact`, the stored send of the same id, or the cancel or
/// speed-up of one.
pub(crate) fn replaceable_send(
    record: &crate::store::persistence_models::TransactionRecord,
    artifact: Option<&crate::send::stages::StoredSend>,
) -> Option<ReplaceableSend> {
    let bitcoin = record.chain_id.takes_utxo_send_options();
    let kind_replaces = record.kind == TransactionKind::Send
        || (bitcoin && record.kind == TransactionKind::CancelSend);
    if !kind_replaces || record.status != TransactionStatus::Pending {
        return None;
    }
    let wallet_id = record
        .wallet_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())?;
    let transaction_hash = record
        .transaction_hash
        .as_deref()
        .map(str::trim)
        .filter(|hash| !hash.is_empty())?;
    let chain = record.chain_id;
    if bitcoin {
        let artifact = artifact.filter(|artifact| {
            artifact.view.id == record.id
                && artifact.view.transaction_hash.as_deref() == Some(transaction_hash)
                && artifact.view.asset == chain.coin_symbol()
                && matches!(
                    artifact.view.operation,
                    None | Some(crate::send::stages::WalletOperation::ReplaceTransaction { .. })
                )
        })?;
        let crate::send::stages::PreparedPayload::AccountTransfer(prepared) = &artifact.prepared
        else {
            return None;
        };
        let raw = hex::decode(artifact.submission.as_ref()?.payload.raw_hex().ok()?).ok()?;
        let signed: bitcoin::Transaction = bitcoin::consensus::deserialize(&raw).ok()?;
        let tenths = u128::from(prepared.fee) * 10 / u128::try_from(signed.vsize()).ok()?.max(1);
        return Some(ReplaceableSend {
            transaction_id: record.id.clone(),
            wallet_id: wallet_id.to_owned(),
            chain_id: chain,
            symbol: record.symbol.clone(),
            to_address: record.address.clone(),
            amount: record.amount.clone(),
            transaction_hash: transaction_hash.to_owned(),
            recorded_nonce: None,
            can_speed_up: record.kind == TransactionKind::Send,
            fee_rate: Some(crate::amount::decimal::from_units(tenths, 1)),
        });
    }
    if !chain.is_evm() {
        return None;
    }
    Some(ReplaceableSend {
        transaction_id: record.id.clone(),
        wallet_id: wallet_id.to_owned(),
        chain_id: chain,
        symbol: record.symbol.clone(),
        to_address: record.address.clone(),
        amount: record.amount.clone(),
        transaction_hash: transaction_hash.to_owned(),
        recorded_nonce: record.nonce,
        can_speed_up: record.deployment_id.as_deref()
            == Some(chain.entry().native_deployment_id.as_str()),
        fee_rate: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::persistence_models::TransactionRecord;

    fn temp_db(label: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "history_derived_{label}_{}_{:?}.sqlite",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        path.to_string_lossy().into_owned()
    }

    fn record(id: &str, wallet: &str, chain: &str, created_at_swift: f64) -> TransactionRecord {
        let json = format!(
            r#"{{"id":"{id}","walletId":"{wallet}","kind":"receive","status":"pending","walletName":"W",
                 "assetDisplayName":"Bitcoin","symbol":"BTC","chainId":"{chain}","amount":"0.5",
                 "address":"bc1qreceive","createdAtUnix":{created_at_swift}}}"#
        );
        serde_json::from_str(&json).expect("a persisted record")
    }

    #[tokio::test]
    async fn records_land_in_the_database_the_service_was_opened_on() {
        let service = WalletService::new(Vec::new()).expect("service");
        assert!(
            service.fetch_all_history_records().await.is_err(),
            "an unopened store has no database to read"
        );

        let db = temp_db("bound");
        service.opened(db.clone()).await.expect("open");
        service
            .upsert_history_records(vec![record(
                "B1B2C3D4-E5F6-7890-ABCD-EF1234567890",
                "w1",
                "bitcoin",
                1_723_507_200.25,
            )])
            .await
            .expect("upsert");

        // Read back through a second service opened on the same file: the
        // record is there, and it is there because the path came from the
        // binding rather than from the call.
        let reopened = WalletService::new(Vec::new()).expect("service");
        reopened.opened(db).await.expect("open");
        assert_eq!(
            reopened
                .fetch_all_history_records()
                .await
                .expect("read")
                .len(),
            1
        );
    }

    /// Every history projection uses the same Unix timestamp.
    #[tokio::test]
    async fn derived_views_use_the_rows_unix_timestamp() {
        let service = WalletService::new(Vec::new()).expect("service");
        let db = temp_db("timestamps");
        service.opened(db.clone()).await.expect("open");
        crate::wallet_db::wallet_upsert(
            &service.bound_database().await.unwrap(),
            &crate::store::state::WalletState::single_address(
                "w1",
                "W",
                crate::registry::Chain::Bitcoin,
                "bc1qreceive",
                None,
                true,
            ),
        )
        .unwrap();
        let payload = record(
            "A1B2C3D4-E5F6-7890-ABCD-EF1234567890",
            "w1",
            "bitcoin",
            1_723_507_200.25,
        );
        service
            .upsert_history_records(vec![payload])
            .await
            .expect("upsert");

        let snapshot = service.transaction_snapshot().await.unwrap();
        let earliest = snapshot.earliest;
        assert_eq!(earliest.len(), 1);
        assert_eq!(earliest[0].earliest_created_at_unix, 1_723_507_200.25);
        // The one record is pending, and the snapshot counts it for a badge.
        assert_eq!(snapshot.pending_count, 1);
    }

    /// A limit past the page cap is cut to it rather than refused, so a caller
    /// follows the cursor without knowing the cap; a zero limit is refused.
    #[tokio::test]
    async fn a_page_larger_than_the_cap_is_cut_to_it() {
        let service = WalletService::new(Vec::new()).expect("service");
        service.opened(temp_db("page_cap")).await.expect("open");
        crate::wallet_db::wallet_upsert(
            &service.bound_database().await.unwrap(),
            &crate::store::state::WalletState::single_address(
                "w1",
                "W",
                crate::registry::Chain::Bitcoin,
                "bc1qreceive",
                None,
                true,
            ),
        )
        .unwrap();
        let cap = crate::service::HISTORY_PAGE_MAX as usize;
        let records = (0..=cap)
            .map(|n| {
                let id = format!("00000000-0000-0000-0000-{n:012}");
                let mut payload = record(&id, "w1", "bitcoin", 1_700_000_000.0 + n as f64);
                payload.transaction_hash = Some(format!("{n:064x}"));
                payload
            })
            .collect();
        service
            .upsert_history_records(records)
            .await
            .expect("upsert");

        let query = |limit| crate::service::HistoryQuery {
            limit,
            ..Default::default()
        };
        let first = service.history_page(query(u32::MAX)).await.expect("page");
        assert_eq!(first.records.len(), cap);
        assert!(first.has_more);
        let rest = service
            .history_page(crate::service::HistoryQuery {
                cursor: first.next_cursor,
                ..query(u32::MAX)
            })
            .await
            .expect("next page");
        assert_eq!(rest.records.len(), 1);
        assert!(!rest.has_more);
        assert!(service.history_page(query(0)).await.is_err());
    }
}

#[cfg(test)]
mod replaceable_tests {
    use super::*;
    use crate::store::persistence_models::TransactionRecord;
    use serde_json::json;
    use std::sync::Arc;

    /// Built from the stored JSON shape so a test says only what it is about.
    /// `overrides` are merged over the base object.
    fn record(
        id: &str,
        chain: &str,
        symbol: &str,
        overrides: serde_json::Value,
    ) -> TransactionRecord {
        let mut value = json!({
            "id": id,
            "walletId": "wallet-1",
            "kind": "send",
            "status": "pending",
            "walletName": "Main",
            "assetDisplayName": chain,
            "deploymentId": crate::registry::Chain::from_str_id(chain).filter(|c| c.coin_symbol() == symbol).map(|c| c.entry().native_deployment_id.clone()),
            "symbol": symbol,
            "chainId": chain,
            "amount": "1.5",
            "address": "0x1111111111111111111111111111111111111111",
            "transactionHash": "0xabc",
            "createdAtUnix": 1_723_507_200.25,
        });
        for (key, patch) in overrides.as_object().expect("overrides object") {
            match patch {
                serde_json::Value::Null => {
                    value.as_object_mut().unwrap().remove(key);
                }
                _ => {
                    value[key] = patch.clone();
                }
            }
        }
        serde_json::from_value(value).expect("stored transaction shape")
    }

    /// The chain named "Ethereum" was the whole rule on the Swift side.
    #[test]
    fn every_evm_chain_offers_replacement_and_nothing_else_does() {
        let ethereum =
            replaceable_send(&record("a", "ethereum", "ETH", json!({})), None).expect("ethereum");
        assert_eq!(ethereum.chain_id, crate::registry::Chain::Ethereum);
        assert!(ethereum.can_speed_up);

        let arbitrum = replaceable_send(&record("b", "arbitrum", "ETH", json!({"nonce": 7})), None)
            .expect("arbitrum");
        assert_eq!(arbitrum.chain_id, crate::registry::Chain::Arbitrum);
        assert_eq!(arbitrum.recorded_nonce, Some(7));
        assert!(arbitrum.can_speed_up);

        for chain in ["bitcoin", "solana", "dogecoin", "monero"] {
            assert!(
                replaceable_send(&record("c", chain, "BTC", json!({})), None).is_none(),
                "{chain}"
            );
        }
    }

    /// A token transfer cannot be rebuilt from the record, so it may be
    /// cancelled but not sped up. `ARB` is Arbitrum's own ticker while its gas
    /// is `ETH`, which is exactly the pair that has to come apart here.
    #[test]
    fn only_a_native_transfer_can_be_sped_up() {
        let token =
            replaceable_send(&record("a", "arbitrum", "ARB", json!({})), None).expect("token send");
        assert!(!token.can_speed_up);
        assert_eq!(token.symbol, "ARB");
        assert!(
            !replaceable_send(&record("b", "ethereum", "USDC", json!({})), None)
                .expect("erc20")
                .can_speed_up
        );
    }

    #[test]
    fn a_row_without_a_pending_send_to_replace_is_not_offered() {
        for overrides in [
            json!({"kind": "receive"}),
            json!({"status": "confirmed"}),
            json!({"status": "failed"}),
            json!({"transactionHash": null}),
            json!({"transactionHash": "  "}),
            json!({"walletId": null}),
            json!({"walletId": " "}),
        ] {
            assert!(
                replaceable_send(&record("a", "ethereum", "ETH", overrides.clone()), None)
                    .is_none(),
                "{overrides}"
            );
        }
    }

    fn database() -> String {
        std::env::temp_dir()
            .join(format!(
                "spectra-replaceable-{}.sqlite",
                crate::store::new_id()
            ))
            .to_string_lossy()
            .into_owned()
    }

    /// The list is the store's, newest first, and survives reopening it.
    #[tokio::test]
    async fn the_store_answers_and_a_reopened_service_answers_the_same() {
        let service = Arc::new(WalletService::new(vec![]).unwrap());
        let db = database();
        service.opened(db.clone()).await.unwrap();
        crate::wallet_db::wallet_upsert(
            &service.bound_database().await.unwrap(),
            &crate::store::state::WalletState::single_address(
                "wallet-1",
                "W",
                crate::registry::Chain::Ethereum,
                "0x1111111111111111111111111111111111111111",
                None,
                true,
            ),
        )
        .unwrap();
        service
            .upsert_history_records(vec![
                record(
                    "11111111-1111-1111-1111-111111111111",
                    "base",
                    "ETH",
                    json!({"createdAtUnix": 1.0}),
                ),
                record(
                    "22222222-2222-2222-2222-222222222222",
                    "optimism",
                    "ETH",
                    json!({"createdAtUnix": 2.0}),
                ),
                record(
                    "33333333-3333-3333-3333-333333333333",
                    "bitcoin",
                    "BTC",
                    json!({"createdAtUnix": 3.0}),
                ),
                record(
                    "44444444-4444-4444-4444-444444444444",
                    "ethereum",
                    "ETH",
                    json!({"status": "confirmed"}),
                ),
            ])
            .await
            .unwrap();

        let expected = vec![
            crate::registry::Chain::Optimism,
            crate::registry::Chain::Base,
        ];
        let chains: Vec<crate::registry::Chain> = service
            .replaceable_sends()
            .await
            .unwrap()
            .into_iter()
            .map(|send| send.chain_id)
            .collect();
        assert_eq!(chains, expected);

        let reopened = Arc::new(WalletService::new(vec![]).unwrap());
        reopened.opened(db).await.unwrap();
        assert_eq!(
            reopened.replaceable_sends().await.unwrap(),
            service.replaceable_sends().await.unwrap()
        );
    }

    /// An unopened store cannot answer any history read: an empty success
    /// would read as "no transactions".
    #[tokio::test]
    async fn an_unopened_store_is_an_error() {
        let service = WalletService::new(vec![]).unwrap();
        assert!(service.replaceable_sends().await.is_err());
        assert!(service.transaction_snapshot().await.is_err());
        assert!(
            service
                .history_page(crate::service::HistoryQuery::default())
                .await
                .is_err()
        );
        assert!(
            service
                .poll_pending_transactions(crate::registry::Chain::Ethereum)
                .await
                .is_err(),
            "unopened storage must not read as no pending transactions"
        );
    }
}

#[cfg(test)]
mod read_failure_tests {
    use super::*;
    #[tokio::test]
    async fn unreadable_history_is_not_an_empty_page() {
        let service = WalletService::new(vec![]).unwrap();
        assert!(service.history_page(Default::default()).await.is_err());
        let path =
            std::env::temp_dir().join(format!("history-refusal-{}.sqlite", crate::store::new_id()));
        service
            .opened(path.to_string_lossy().into_owned())
            .await
            .unwrap();
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("DROP TABLE history_records", []).unwrap();
        assert!(service.history_page(Default::default()).await.is_err());
        assert!(service.transaction_snapshot().await.is_err());
    }
}
