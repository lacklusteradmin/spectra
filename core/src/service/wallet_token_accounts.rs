//! A Solana wallet's empty token accounts, and closing them to get their
//! rent back.
//!
//! Every SPL or Token-2022 token a Solana address has held sits in a token
//! account that keeps about 0.002 SOL of rent, and sending a token's whole
//! balance away leaves the account behind, empty. Closing one returns its
//! rent to the owner. Core lists the empty accounts with what each returns,
//! refuses those the network would not close, and closes up to 20 in one
//! transaction through the ordinary send stages under
//! [`WalletOperation::CloseTokenAccounts`].

use super::*;
use crate::send::solana::{MAX_CLOSED_ACCOUNTS, PreparedSolanaAccountClosure, SolDebit};
use crate::send::stages::{PreparedPayload, SendArtifact, SendArtifactReview, WalletOperation};

const NOT_SOLANA: &str = "Only a Solana wallet holds token accounts.";

/// One empty token account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct EmptyTokenAccount {
    pub address: String,
    pub mint: String,
    /// The token's symbol where Spectra knows it, else the mint.
    pub symbol: String,
    /// Whether the account is a Token-2022 one.
    pub token_2022: bool,
    /// The rent closing it returns, as an exact decimal of SOL.
    pub rent: String,
    /// Why the network would not close it; `None` when it can be closed.
    pub blocked: Option<String>,
}

/// A wallet's empty token accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct EmptyTokenAccounts {
    pub accounts: Vec<EmptyTokenAccount>,
    /// The rent the closable ones return together, as an exact decimal of
    /// SOL.
    pub reclaimable: String,
}

/// Why the network would refuse closing `account` for `owner`, or `None`.
fn closure_blocked(
    account: &crate::api::solana_json_rpc::SolanaTokenAccount,
    owner: &str,
) -> Option<&'static str> {
    if account.amount != 0 {
        Some("The account still holds tokens.")
    } else if account.owner != owner {
        Some("The wallet does not own this account.")
    } else if account
        .close_authority
        .as_deref()
        .is_some_and(|authority| authority != owner)
    {
        Some("Another address holds this account's close authority.")
    } else if account.frozen {
        Some("The token's issuer froze this account.")
    } else if account.withheld != 0 {
        Some("Transfer fees are withheld in this account until the issuer collects them.")
    } else {
        None
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// The wallet's empty token accounts and the rent each returns, read
    /// from a verified node; the ones the network would not close say why.
    pub async fn wallet_empty_token_accounts(
        &self,
        wallet_id: String,
    ) -> Result<EmptyTokenAccounts, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let (_, chain, owner) = this
                .action_wallet(&wallet_id, WalletAction::TokenAccounts, NOT_SOLANA)
                .await?;
            let state = this.app_state().await;
            let decimals = u32::from(chain.native_decimals());
            let mut reclaimable = 0u128;
            let accounts = this
                .solana_client(chain)
                .await?
                .fetch_token_accounts(&owner)
                .await?
                .into_iter()
                .filter(|account| account.amount == 0)
                .map(|account| {
                    let blocked = closure_blocked(&account, &owner);
                    if blocked.is_none() {
                        reclaimable += u128::from(account.lamports);
                    }
                    EmptyTokenAccount {
                        symbol: super::send_records::send_asset_names(
                            &state,
                            chain,
                            Some(&account.mint),
                        )
                        .0,
                        token_2022: account.program
                            == crate::api::solana_json_rpc::TOKEN_PROGRAMS[1],
                        rent: crate::amount::decimal::from_units(
                            u128::from(account.lamports),
                            decimals,
                        ),
                        blocked: blocked.map(str::to_string),
                        address: account.address,
                        mint: account.mint,
                    }
                })
                .collect();
            Ok(EmptyTokenAccounts {
                accounts,
                reclaimable: crate::amount::decimal::from_units(reclaimable, decimals),
            })
        })
        .await
    }

    /// Build the transaction that closes empty token accounts into the
    /// wallet: `accounts`, or with none named every closable one, at most 20
    /// at once. Prepared and stored like any send, to be signed and
    /// broadcast through the same stages. An account the network would not
    /// close is refused.
    pub async fn build_token_account_closure(
        &self,
        wallet_id: String,
        accounts: Vec<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let (_, chain, owner) = this
                .action_wallet(&wallet_id, WalletAction::TokenAccounts, NOT_SOLANA)
                .await?;
            if this.stored_wallet(&wallet_id).await?.is_watch_only() {
                return Err(SpectraBridgeError::invalid(
                    "a watch-only wallet cannot send",
                ));
            }
            let client = this.solana_client(chain).await?;
            let held = client.fetch_token_accounts(&owner).await?;
            let chosen: Vec<_> = if accounts.is_empty() {
                held.iter()
                    .filter(|account| {
                        account.amount == 0 && closure_blocked(account, &owner).is_none()
                    })
                    .take(MAX_CLOSED_ACCOUNTS)
                    .collect()
            } else {
                if accounts.len() > MAX_CLOSED_ACCOUNTS {
                    return Err(SpectraBridgeError::invalid(
                        "One transaction closes at most 20 accounts.",
                    ));
                }
                let mut chosen = Vec::new();
                for address in &accounts {
                    let account = held
                        .iter()
                        .find(|account| account.address == *address)
                        .ok_or_else(|| {
                            SpectraBridgeError::refused(
                                "%@ is not a token account of this wallet.",
                                [address],
                            )
                        })?;
                    if let Some(reason) = closure_blocked(account, &owner) {
                        return Err(SpectraBridgeError::invalid(reason));
                    }
                    if !chosen.contains(&account) {
                        chosen.push(account);
                    }
                }
                chosen
            };
            if chosen.is_empty() {
                return Err(SpectraBridgeError::invalid(
                    "The wallet has no empty token accounts to close.",
                ));
            }
            let rent: u128 = chosen
                .iter()
                .map(|account| u128::from(account.lamports))
                .sum();
            let pairs: Vec<(String, String)> = chosen
                .iter()
                .map(|account| (account.address.clone(), account.program.clone()))
                .collect();
            let blockhash = client.fetch_recent_blockhash().await?;
            let trial =
                PreparedSolanaAccountClosure::prepare(&owner, pairs.clone(), &blockhash, 0)?;
            let fee = client
                .fetch_staking_message_fee(&trial.transaction.message)
                .await?;
            // The fee is taken, and what it leaves checked, before any rent
            // comes back.
            crate::send::solana::sender_pays_fee(
                &client,
                &trial.transaction.payer,
                fee,
                SolDebit::Credit(u64::try_from(rent).map_err(SpectraBridgeError::invalid)?),
            )
            .await?;
            let prepared = PreparedSolanaAccountClosure::prepare(&owner, pairs, &blockhash, fee)?;
            let decimals = u32::from(chain.native_decimals());
            let network_fee = crate::amount::decimal::from_units(u128::from(fee), decimals);
            let rent = crate::amount::decimal::from_units(rent, decimals);
            let request = crate::send::SendExecutionRequest {
                chain_id: chain,
                wallet_id: wallet_id.clone(),
                password: None,
                to_address: owner.clone(),
                amount_str: rent.clone(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: Some(network_fee.clone()),
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            };
            let signing_payload_hex = hex::encode(&prepared.transaction.message);
            let closed = prepared
                .accounts
                .iter()
                .map(|(account, _)| account.clone())
                .collect();
            let prepared = PreparedPayload::SolanaAccountClosure(prepared);
            this.save_prepared_send(crate::send::stages::NewArtifact {
                sender: owner.clone(),
                asset: chain.coin_symbol().into(),
                symbol: chain.coin_symbol().into(),
                staking: None,
                operation: Some(WalletOperation::CloseTokenAccounts {
                    accounts: closed,
                    rent,
                }),
                review: SendArtifactReview::default(),
                signing_payload_hex,
                request,
                prepared,
            })
            .await
        })
        .await
    }
}

impl WalletService {
    async fn solana_client(&self, chain: Chain) -> Result<SolanaClient, SpectraBridgeError> {
        let client = SolanaClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        );
        Ok(client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::solana_json_rpc::SolanaTokenAccount;

    const OWNER: &str = "AKnL4NNf3DGWZJS6cPknBuEGnVsV4A4m5tgebLHaRSZ9";

    fn empty() -> SolanaTokenAccount {
        SolanaTokenAccount {
            address: "29d2S7vB453rNYFdR5Ycwt7y9haRT5fwVwL9zTmBhfV2".into(),
            program: crate::api::solana_json_rpc::TOKEN_PROGRAMS[1].into(),
            mint: "3JF3sEqM796hk5WFqA6EtmEwJQ9quALszsfJyvXNQKy3".into(),
            owner: OWNER.into(),
            amount: 0,
            lamports: 2_039_280,
            close_authority: None,
            frozen: false,
            withheld: 0,
        }
    }

    /// Each reason the token programs refuse `CloseAccount`, and the owner
    /// closing its own empty account.
    #[test]
    fn only_what_the_network_closes_is_closable() {
        assert_eq!(closure_blocked(&empty(), OWNER), None);
        assert_eq!(
            closure_blocked(
                &SolanaTokenAccount {
                    close_authority: Some(OWNER.into()),
                    ..empty()
                },
                OWNER
            ),
            None
        );
        for (account, words) in [
            (
                SolanaTokenAccount {
                    amount: 1,
                    ..empty()
                },
                "holds tokens",
            ),
            (
                SolanaTokenAccount {
                    owner: "someone".into(),
                    ..empty()
                },
                "does not own",
            ),
            (
                SolanaTokenAccount {
                    close_authority: Some("someone".into()),
                    ..empty()
                },
                "close authority",
            ),
            (
                SolanaTokenAccount {
                    frozen: true,
                    ..empty()
                },
                "froze",
            ),
            (
                SolanaTokenAccount {
                    withheld: 5,
                    ..empty()
                },
                "withheld",
            ),
        ] {
            assert!(
                closure_blocked(&account, OWNER).is_some_and(|reason| reason.contains(words)),
                "{words}"
            );
        }
    }

    /// A Solana wallet whose node holds, under each token program, the
    /// accounts `accounts(owner)` gives, and `balance` lamports of SOL.
    async fn wallet(
        accounts: fn(&str) -> Vec<(&'static str, serde_json::Value)>,
        balance: u64,
    ) -> (
        crate::service::loopback_service::OpenService,
        wiremock::MockServer,
        String,
        String,
    ) {
        use serde_json::{Value, json};
        use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
        let service = crate::service::loopback_service::open().await;
        let wallet = service
            .import(crate::derivation::setup::tests::fixture(
                Chain::Solana,
                crate::derivation::setup::WalletSetupMethod::ImportPhrase,
            ))
            .await;
        let owner = service.address(&wallet, Chain::Solana).await;
        let held = accounts(&owner);
        let server = MockServer::start().await;
        let answering = owner.clone();
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let body: Value = serde_json::from_slice(&request.body).unwrap();
                let params = &body["params"];
                let result = match body["method"].as_str().unwrap() {
                    "getGenesisHash" => json!(Chain::Solana.solana_genesis_hash().unwrap()),
                    "getTokenAccountsByOwner" => {
                        assert_eq!(params[0], answering.as_str());
                        let program = params[1]["programId"].as_str().unwrap();
                        json!({"value": held
                            .iter()
                            .filter(|(p, _)| *p == program)
                            .map(|(_, account)| account.clone())
                            .collect::<Vec<_>>()})
                    }
                    "getLatestBlockhash" => {
                        json!({"value": {"blockhash": address(0x77), "lastValidBlockHeight": 1000}})
                    }
                    // One signature.
                    "getFeeForMessage" => json!({"value": 5_000}),
                    "getBalance" => json!({"value": balance}),
                    "isBlockhashValid" => json!({"value": true}),
                    // An empty account's, the owner's.
                    "getMinimumBalanceForRentExemption" => {
                        assert_eq!(params[0], 0);
                        json!(890_880)
                    }
                    other => panic!("unexpected Solana call {other}"),
                };
                ResponseTemplate::new(200)
                    .set_body_json(json!({"jsonrpc": "2.0", "id": body["id"], "result": result}))
            })
            .mount(&server)
            .await;
        service
            .use_endpoint(
                Chain::Solana,
                crate::api::endpoint::EndpointApi::SolanaJsonRpc,
                &[
                    EndpointCapability::Balance,
                    EndpointCapability::Fee,
                    EndpointCapability::Broadcast,
                    EndpointCapability::Verification,
                ],
                &server.uri(),
            )
            .await;
        (service, server, wallet, owner)
    }

    fn address(byte: u8) -> String {
        bs58::encode([byte; 32]).into_string()
    }

    /// A token account as `getTokenAccountsByOwner` parses it.
    fn parsed(
        byte: u8,
        owner: &str,
        amount: u64,
        lamports: u64,
        extra: serde_json::Value,
    ) -> serde_json::Value {
        let mut info = serde_json::json!({"mint": address(byte + 1), "owner": owner,
            "state": "initialized", "tokenAmount": {"amount": amount.to_string(), "decimals": 6}});
        info.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::json!({"pubkey": address(byte), "account": {"lamports": lamports,
            "data": {"parsed": {"info": info}}}})
    }

    fn held(owner: &str) -> Vec<(&'static str, serde_json::Value)> {
        use serde_json::json;
        let [spl, token_2022] = crate::api::solana_json_rpc::TOKEN_PROGRAMS;
        vec![
            (spl, parsed(0x11, owner, 0, 2_039_280, json!({}))),
            (spl, parsed(0x44, owner, 7, 2_039_280, json!({}))),
            (
                spl,
                parsed(
                    0x55,
                    owner,
                    0,
                    2_039_280,
                    json!({"closeAuthority": address(9)}),
                ),
            ),
            (
                token_2022,
                parsed(
                    0x33,
                    owner,
                    0,
                    2_039_280,
                    json!({"extensions": [{"extension": "transferFeeAmount",
                        "state": {"withheldAmount": 5}}]}),
                ),
            ),
            (token_2022, parsed(0x22, owner, 0, 2_074_080, json!({}))),
        ]
    }

    /// The wallet's empty token accounts under both programs, each with its
    /// rent and, read from its parsed extensions and authorities, what stops
    /// the network closing it; only the closable ones' rent is reclaimable.
    #[tokio::test]
    async fn empty_token_accounts_are_listed_with_their_rent_and_blocks() {
        let (service, _server, wallet, _owner) = wallet(held, 1_000_000).await;
        let empty = service.wallet_empty_token_accounts(wallet).await.unwrap();
        let listed: Vec<_> = empty
            .accounts
            .iter()
            .map(|a| {
                (
                    a.address.clone(),
                    a.token_2022,
                    a.rent.as_str(),
                    a.blocked.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                (address(0x11), false, "0.00203928", None),
                (
                    address(0x55),
                    false,
                    "0.00203928",
                    Some("Another address holds this account's close authority.")
                ),
                (
                    address(0x33),
                    true,
                    "0.00203928",
                    Some(
                        "Transfer fees are withheld in this account until the issuer collects them."
                    )
                ),
                (address(0x22), true, "0.00207408", None),
            ]
        );
        assert_eq!(empty.reclaimable, "0.00411336");
    }

    /// Closing an address that is none of the wallet's token accounts is
    /// refused, and nothing is stored.
    #[tokio::test]
    async fn closing_what_is_no_token_account_of_the_wallet_is_refused() {
        let (service, _server, wallet, _owner) = wallet(held, 1_000_000).await;
        let refusal = service
            .build_token_account_closure(wallet, vec![address(0x66)])
            .await
            .unwrap_err()
            .to_string();
        assert!(
            refusal.contains("is not a token account of this wallet"),
            "{refusal}"
        );
        assert!(service.list_sends().await.unwrap().is_empty());
    }

    /// The fee is taken, and what it leaves the owner checked, before the
    /// closed accounts' rent comes back: SOL the fee leaves above nothing
    /// and below an empty account's rent-exempt minimum is refused, as is
    /// SOL short of the fee, and nothing is stored. SOL the fee empties, or
    /// leaves at the minimum, closes them.
    #[tokio::test]
    async fn a_closure_whose_fee_leaves_the_owner_below_rent_exemption_is_refused() {
        for (balance, words) in [
            (
                5_001,
                "Insufficient SOL to leave the 0.00089088 SOL the account must keep after this send (requires 0.00089588 SOL).",
            ),
            (4_999, "Insufficient SOL for the network fee"),
        ] {
            let (service, _server, wallet, _owner) = wallet(held, balance).await;
            let refusal = service
                .build_token_account_closure(wallet, vec![])
                .await
                .unwrap_err()
                .to_string();
            assert!(refusal.contains(words), "{balance}: {refusal}");
            assert!(service.list_sends().await.unwrap().is_empty());
        }
        for balance in [5_000, 5_000 + 890_880] {
            let (service, _server, wallet, _owner) = wallet(held, balance).await;
            let built = service
                .build_token_account_closure(wallet, vec![])
                .await
                .unwrap();
            assert_eq!(built.review.network_fee.unwrap().amount, "0.000005");
        }
    }

    /// SOL spent after the review is read again before signing: a closure
    /// whose fee would now leave the owner below an empty account's
    /// rent-exempt minimum is refused, and one whose fee still empties the
    /// owner or leaves the minimum is signed.
    #[tokio::test]
    async fn a_reviewed_closure_is_refused_when_the_owners_sol_changed_before_signing() {
        use wiremock::{Mock, ResponseTemplate, matchers::body_string_contains};
        for (balance, refused) in [(5_001u64, true), (5_000, false)] {
            let (service, server, wallet, _owner) = wallet(held, 1_000_000).await;
            let built = service
                .build_token_account_closure(wallet, vec![])
                .await
                .unwrap();
            Mock::given(body_string_contains("getBalance"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "jsonrpc": "2.0", "id": 1, "result": {"value": balance}
                })))
                .with_priority(1)
                .mount(&server)
                .await;
            let signed = service
                .sign_send(built.id.clone(), built.review_digest.clone(), None, None)
                .await;
            if refused {
                let refusal = signed.unwrap_err().to_string();
                assert!(
                    refusal.contains("the account must keep after this send"),
                    "{refusal}"
                );
            } else {
                signed.unwrap();
            }
        }
    }
}
