use super::*;

fn reseal(stored: &mut StoredSend) {
    stored.view.prepared_fields =
        crate::send::prepared_fields::prepared_fields(&stored.prepared).unwrap();
    stored.view.review_digest = stored.digest().unwrap();
}

mod nft_tests {
    use super::*;
    use crate::registry::NftStandard;

    const OWNER: &str = "0x1111111111111111111111111111111111111111";
    const RECIPIENT: &str = "0x2222222222222222222222222222222222222222";
    const CONTRACT: &str = "0x3333333333333333333333333333333333333333";

    /// A stored NFT transfer exactly as `build_nft_transfer` stores one.
    fn transfer(standard: NftStandard, token_id: &str, quantity: &str) -> StoredSend {
        let prepared = PreparedPayload::Evm(crate::send::evm::PreparedEvmTransaction {
            chain_id: 1,
            nonce: 7,
            max_fee_per_gas: 3,
            max_priority_fee_per_gas: 1,
            gas_limit: 90_000,
            to: CONTRACT.into(),
            value_wei: 0,
            data: crate::send::evm::encode_nft_transfer(
                standard, OWNER, RECIPIENT, token_id, quantity,
            )
            .unwrap(),
            access_list: vec![],
            additional_fee_wei: 0,
        });
        let mut stored = StoredSend {
            view: SendArtifact {
                id: "nft".into(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: "wallet".into(),
                chain_id: crate::registry::Chain::Ethereum,
                sender: OWNER.into(),
                recipient: RECIPIENT.into(),
                amount: quantity.into(),
                asset: CONTRACT.into(),
                symbol: "APE".into(),
                staking: None,
                operation: Some(WalletOperation::TransferNft {
                    contract: CONTRACT.into(),
                    standard,
                    token_id: token_id.into(),
                    quantity: quantity.into(),
                    collection: "Apes".into(),
                }),
                created_at: 1.0,
                review_digest: String::new(),
                review: SendArtifactReview {
                    network_fee: Some(NetworkFee {
                        amount: "0.00000000000027".into(),
                        bound: FeeBound::AtMost,
                        value: None,
                    }),
                    ..SendArtifactReview::default()
                },
                prepared_fields: Vec::new(),
                signing_payload_hex: String::new(),
                signed_payload: None,
                transaction_hash: None,
                attempts: vec![],
                selected_endpoints: vec![],
                memo: None,
                additional_payments: Vec::new(),
            },
            request: crate::send::SendExecutionRequest {
                chain_id: crate::registry::Chain::Ethereum,
                wallet_id: "wallet".into(),
                password: None,
                to_address: RECIPIENT.into(),
                amount_str: quantity.into(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: None,
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            },
            prepared,
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: vec![],
        };
        reseal(&mut stored);
        stored
    }

    /// A row's prepared fields are its typed content's, whatever the row
    /// says of them: a row written with none, with others, or before they
    /// were rows at all loads with the content's own.
    #[test]
    fn a_stored_row_s_prepared_fields_are_derived_from_its_content() {
        let stored = transfer(NftStandard::Erc721, "7", "1");
        let derived = stored.view.prepared_fields.clone();
        assert!(
            derived
                .iter()
                .any(|field| field.name == "gas_limit" && field.value == "90000")
        );
        let mut row = serde_json::to_value(&stored).unwrap();
        for written in [
            serde_json::json!([]),
            serde_json::json!([{"name": "gas_limit", "value": "1"}]),
        ] {
            row["view"]["prepared_fields"] = written;
            let loaded = StoredSend::decode(&row.to_string()).unwrap();
            assert_eq!(loaded.view.prepared_fields, derived);
            loaded.validate().unwrap();
        }
        let view = row["view"].as_object_mut().unwrap();
        view.remove("prepared_fields");
        view.insert("prepared_details".into(), "{\"Evm\": {}}".into());
        assert_eq!(
            StoredSend::decode(&row.to_string())
                .unwrap()
                .view
                .prepared_fields,
            derived
        );
    }

    /// What a tamperer with the database would do after an edit: make the
    /// stored artifact consistent with itself again.
    fn evm(stored: &mut StoredSend) -> &mut crate::send::evm::PreparedEvmTransaction {
        match &mut stored.prepared {
            PreparedPayload::Evm(prepared) => prepared,
            _ => unreachable!(),
        }
    }

    fn operation(stored: &mut StoredSend) -> (&mut String, &mut String) {
        match stored.view.operation.as_mut().unwrap() {
            WalletOperation::TransferNft {
                token_id, quantity, ..
            } => (token_id, quantity),
            _ => unreachable!(),
        }
    }

    /// An NFT transfer signs exactly the reviewed call: the collection's
    /// `safeTransferFrom` of that token and quantity, from the wallet to the
    /// reviewed recipient, with no value. Any other call under its name, even
    /// one consistent with itself, is refused.
    #[test]
    fn only_the_reviewed_transfer_is_signed() {
        for (standard, id, quantity) in [
            (NftStandard::Erc721, "1234", "1"),
            (NftStandard::Erc1155, "7", "3"),
        ] {
            transfer(standard, id, quantity).validate().unwrap();
            let tampers: Vec<(&str, Box<dyn Fn(&mut StoredSend)>)> = vec![
                (
                    "another token",
                    Box::new(|s| *operation(s).0 = "1235".into()),
                ),
                (
                    "another collection",
                    Box::new(|s| evm(s).to = RECIPIENT.into()),
                ),
                ("ether attached", Box::new(|s| evm(s).value_wei = 1)),
                (
                    "another call",
                    Box::new(|s| {
                        evm(s).data = crate::send::evm::encode_erc20_transfer(RECIPIENT, 1).unwrap()
                    }),
                ),
                (
                    "another recipient",
                    Box::new(|s| {
                        s.view.recipient = CONTRACT.into();
                        s.request.to_address = CONTRACT.into();
                    }),
                ),
                ("another fee", Box::new(|s| evm(s).max_fee_per_gas = 4)),
            ];
            for (what, tamper) in tampers {
                let mut stored = transfer(standard, id, quantity);
                tamper(&mut stored);
                reseal(&mut stored);
                let error = stored.validate().unwrap_err().to_string();
                assert!(error.contains("operation was altered"), "{what}: {error}");
            }
            // The amount on screen is the quantity in the call.
            let mut stored = transfer(standard, id, quantity);
            stored.view.amount = "2".into();
            stored.request.amount_str = "2".into();
            reseal(&mut stored);
            assert!(stored.validate().is_err());
            // An operation dropped from the artifact leaves an NFT call unnamed:
            // the digest that bound it fails.
            let mut stored = transfer(standard, id, quantity);
            stored.view.operation = None;
            assert!(stored.validate().is_err());
        }
        // An ERC-721 transfer is one token: a quantity of two encodes no call.
        let mut stored = transfer(NftStandard::Erc721, "1", "1");
        *operation(&mut stored).1 = "2".into();
        stored.view.amount = "2".into();
        stored.request.amount_str = "2".into();
        reseal(&mut stored);
        assert!(stored.validate().is_err());
    }

    const ME: &str = "addr1qx2kd28nq8ac5prwg32hhvudlwggpgfp8utlyqxu6wqgz62f79qsdmm5dsknt9ecr5w468r9ey0fxwkdrwh08ly3tu9sy0f4qd";
    const THEM: &str = "addr1q8zup8m9ue3p98kxlxl9q8rnyan8hw3ul282tsl9s326dfj088lvedv4zckcj24arcpasr0gua4c5gq4zw2rpcpjk2lq8cmd9l";
    const POLICY: &str = "d5e6bf0500378d4f0da4e8dde6becec7621cd8cbf5cbb9b87013d4cc";
    const NAME: &str = "537061636542756430";

    fn cardano(stored: &mut StoredSend) -> &mut crate::send::cardano::PreparedCardanoTransaction {
        match &mut stored.prepared {
            PreparedPayload::Cardano(prepared) => prepared,
            _ => unreachable!(),
        }
    }

    /// A stored Cardano NFT transfer as `build_nft_transfer` stores one:
    /// SpaceBud #0 and the ADA it needs to the recipient, the rest back.
    fn cardano_transfer() -> StoredSend {
        use crate::send::cardano::{CardanoAssetAmount, CardanoInput, CardanoOutput};
        let asset = format!("{POLICY}.{NAME}");
        let held = |quantity| {
            vec![CardanoAssetAmount {
                asset: asset.clone(),
                quantity,
            }]
        };
        let mut stored = transfer(NftStandard::Erc721, "1", "1");
        stored.prepared =
            PreparedPayload::Cardano(crate::send::cardano::PreparedCardanoTransaction {
                inputs: vec![CardanoInput {
                    address: ME.into(),
                    path: None,
                    tx_hash: "11".repeat(32),
                    tx_index: 0,
                    lovelace: 5_000_000,
                    assets: held(1),
                }],
                outputs: vec![
                    CardanoOutput {
                        address: THEM.into(),
                        lovelace: 1_150_000,
                        assets: held(1),
                    },
                    CardanoOutput {
                        address: ME.into(),
                        lovelace: 3_680_000,
                        assets: vec![],
                    },
                ],
                fee: 170_000,
                ttl: 7200,
                script: None,
                message: vec![],
                staking: None,
            });
        stored.view.chain_id = crate::registry::Chain::Cardano;
        stored.request.chain_id = crate::registry::Chain::Cardano;
        (stored.view.sender, stored.view.recipient) = (ME.into(), THEM.into());
        stored.request.to_address = THEM.into();
        (stored.view.asset, stored.view.symbol) = (asset.clone(), "SpaceBud #0".into());
        stored.request.contract_address = Some(asset);
        stored.request.token_decimals = Some(0);
        stored.view.operation = Some(WalletOperation::TransferNft {
            contract: POLICY.into(),
            standard: NftStandard::Cip25,
            token_id: NAME.into(),
            quantity: "1".into(),
            collection: "SpaceBud #0".into(),
        });
        stored.view.review.network_fee = Some(NetworkFee {
            amount: "0.17".into(),
            bound: FeeBound::Exact,
            value: None,
        });
        reseal(&mut stored);
        stored
    }

    /// A Cardano NFT transfer signs exactly the reviewed payment: the token
    /// alone to the reviewed recipient first, with no message or staking.
    /// Any other transaction under its name, even one consistent with
    /// itself, is refused.
    #[test]
    fn only_the_reviewed_cardano_transfer_is_signed() {
        use crate::send::cardano::CardanoAssetAmount;
        cardano_transfer().validate().unwrap();
        let tampers: Vec<(&str, Box<dyn Fn(&mut StoredSend)>)> = vec![
            ("another token", Box::new(|s| *operation(s).0 = "00".into())),
            (
                "the token kept",
                Box::new(|s| {
                    let outputs = &mut cardano(s).outputs;
                    outputs[1].assets = std::mem::take(&mut outputs[0].assets);
                }),
            ),
            (
                "another asset with it",
                Box::new(|s| {
                    cardano(s).outputs[0].assets.push(CardanoAssetAmount {
                        asset: format!("{}.01", "a".repeat(56)),
                        quantity: 1,
                    })
                }),
            ),
            (
                "a message",
                Box::new(|s| cardano(s).message = vec!["hi".into()]),
            ),
            (
                "another recipient",
                Box::new(|s| {
                    s.view.recipient = ME.into();
                    s.request.to_address = ME.into();
                }),
            ),
            ("another fee", Box::new(|s| cardano(s).fee = 180_000)),
        ];
        for (what, tamper) in tampers {
            let mut stored = cardano_transfer();
            tamper(&mut stored);
            reseal(&mut stored);
            let error = stored.validate().unwrap_err().to_string();
            assert!(error.contains("altered"), "{what}: {error}");
        }
    }
}

mod zcash_shielded_tests {
    use super::*;
    use crate::send::zcash_shielded::{PreparedZcashShielded, ZcashPayment};

    const SENDER: &str = "t1XVXWCvpMgBvUaed4XDqWtgQgJSu1Ghz7F";
    const RECIPIENT: &str = "u1hekqggren38vzwhnny8vewspf9j59nxaly64ese097lmedgnyzv979k9rh00wj7lyhfxjkvwee5rw44vppm656k4qyp6fxq99588xm68mryat0nejep54e2g2ge23vpn0u5u23gpnzc63teksttlk455q8xxm0j9m8e76mg4lqh752r4";
    const OWN: &str = "u14hxpxnwfzfujl6n36gfpr2e90mxzupmaksy3ly7ztgcey8qa06703yutk3m3u46tfkeywk9w69atu6zmdlp0lekh8jpsxmpzngrspf379dtgyvyfggtqlyvcq3wjr5y5xngex2qtsxheywdyzdfalk5clnms8wy3fje0j560wvsjm6d8";

    /// A stored shielded artifact as `store_zcash_shielded` stores one: a
    /// payment of 0.3 ZEC with a memo, or shielding 0.49985 ZEC.
    fn stored(shielding: bool) -> StoredSend {
        let prepared = if shielding {
            PreparedZcashShielded {
                proposal_hex: "00".into(),
                payments: vec![],
                fee_zat: 15_000,
                transparent_in_zat: 50_000_000,
                shielded_in_zat: 0,
                change_zat: 49_985_000,
                ephemeral_zat: 0,
                spends_sapling: false,
                uses_sapling: false,
            }
        } else {
            PreparedZcashShielded {
                proposal_hex: "00".into(),
                payments: vec![ZcashPayment {
                    address: RECIPIENT.into(),
                    zatoshis: 30_000_000,
                    memo: Some("thanks".into()),
                }],
                fee_zat: 10_000,
                transparent_in_zat: 0,
                shielded_in_zat: 150_000_000,
                change_zat: 119_990_000,
                ephemeral_zat: 0,
                spends_sapling: false,
                uses_sapling: false,
            }
        };
        let (recipient, amount) = if shielding {
            (OWN, "0.49985")
        } else {
            (RECIPIENT, "0.3")
        };
        let mut stored = StoredSend {
            view: SendArtifact {
                id: "zec".into(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: "wallet".into(),
                chain_id: crate::registry::Chain::Zcash,
                sender: SENDER.into(),
                recipient: recipient.into(),
                amount: amount.into(),
                asset: "ZEC".into(),
                symbol: "ZEC".into(),
                staking: None,
                operation: Some(if shielding {
                    WalletOperation::ShieldTransparent {
                        amount: amount.into(),
                    }
                } else {
                    WalletOperation::ShieldedPayment {
                        memo: Some("thanks".into()),
                    }
                }),
                created_at: 1.0,
                review_digest: String::new(),
                review: SendArtifactReview {
                    network_fee: Some(NetworkFee {
                        amount: (if shielding { "0.00015" } else { "0.0001" }).into(),
                        bound: FeeBound::Exact,
                        value: None,
                    }),
                    ..SendArtifactReview::default()
                },
                prepared_fields: Vec::new(),
                signing_payload_hex: String::new(),
                signed_payload: None,
                transaction_hash: None,
                attempts: vec![],
                selected_endpoints: vec![],
                memo: None,
                additional_payments: Vec::new(),
            },
            request: crate::send::SendExecutionRequest {
                chain_id: crate::registry::Chain::Zcash,
                wallet_id: "wallet".into(),
                password: None,
                to_address: recipient.into(),
                amount_str: amount.into(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: None,
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            },
            prepared: PreparedPayload::ZcashShielded(prepared),
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: vec![],
        };
        reseal(&mut stored);
        stored
    }

    /// What a tamperer with the database would do after an edit: make the
    /// stored artifact consistent with itself again.
    fn prepared(stored: &mut StoredSend) -> &mut PreparedZcashShielded {
        match &mut stored.prepared {
            PreparedPayload::ZcashShielded(prepared) => prepared,
            _ => unreachable!(),
        }
    }

    fn memo(stored: &mut StoredSend) -> &mut Option<String> {
        match stored.view.operation.as_mut().unwrap() {
            WalletOperation::ShieldedPayment { memo, .. } => memo,
            _ => unreachable!(),
        }
    }

    fn refused(shielding: bool, what: &str, tamper: impl Fn(&mut StoredSend)) {
        let mut stored = stored(shielding);
        tamper(&mut stored);
        reseal(&mut stored);
        let error = stored.validate().unwrap_err().to_string();
        assert!(error.contains("operation was altered"), "{what}: {error}");
    }

    /// A shielded payment shows what its proposal pays: the one recipient, the
    /// amount, the memo and the fee, from shielded notes alone.
    #[test]
    fn a_shielded_payment_shows_what_it_pays() {
        stored(false).validate().unwrap();
        refused(false, "another recipient", |s| {
            s.view.recipient = OWN.into();
            s.request.to_address = OWN.into();
        });
        refused(false, "another amount", |s| {
            s.view.amount = "0.31".into();
            s.request.amount_str = "0.31".into();
        });
        refused(false, "another memo", |s| {
            *memo(s) = Some("thank you".into())
        });
        refused(false, "a memo hidden", |s| *memo(s) = None);
        refused(false, "another fee", |s| prepared(s).fee_zat = 15_000);
        refused(false, "a second payment", |s| {
            let payment = prepared(s).payments[0].clone();
            prepared(s).payments.push(payment);
        });
        refused(false, "transparent funds spent", |s| {
            prepared(s).transparent_in_zat = 1
        });
        refused(false, "named a shielding", |s| {
            s.view.operation = Some(WalletOperation::ShieldTransparent {
                amount: "0.3".into(),
            })
        });
        refused(false, "unnamed", |s| s.view.operation = None);
    }

    /// A shielded payment to several recipients shows each further one, its
    /// amount and memo, in the order the proposal pays them.
    #[test]
    fn a_shielded_payment_to_several_shows_each() {
        let further = |memo: Option<&str>, amount: &str| crate::send::SendPayment {
            address: OWN.into(),
            amount: amount.into(),
            memo: memo.map(str::to_string),
        };
        let reviewed = |payments: Vec<crate::send::SendPayment>| {
            move |s: &mut StoredSend| {
                s.view.additional_payments = payments.clone();
                s.request.additional_payments = payments.clone();
            }
        };
        let several = || {
            let mut stored = stored(false);
            prepared(&mut stored).payments.push(ZcashPayment {
                address: OWN.into(),
                zatoshis: 5_000_000,
                memo: Some("second".into()),
            });
            reviewed(vec![further(Some("second"), "0.05")])(&mut stored);
            reseal(&mut stored);
            stored
        };
        several().validate().unwrap();
        let refused = |what: &str, tamper: &dyn Fn(&mut StoredSend)| {
            let mut stored = several();
            tamper(&mut stored);
            reseal(&mut stored);
            let error = stored.validate().unwrap_err().to_string();
            assert!(error.contains("operation was altered"), "{what}: {error}");
        };
        refused(
            "another amount",
            &reviewed(vec![further(Some("second"), "0.06")]),
        );
        refused(
            "another memo",
            &reviewed(vec![further(Some("third"), "0.05")]),
        );
        refused("its memo hidden", &reviewed(vec![further(None, "0.05")]));
        refused("one hidden", &reviewed(Vec::new()));
        refused("in another order", &|s| prepared(s).payments.reverse());
    }

    /// Shielding pays no one: every transparent input moves to the wallet's own
    /// shielded pool, and the amount shown is what arrives there.
    #[test]
    fn shielding_moves_only_the_wallets_own_funds() {
        stored(true).validate().unwrap();
        refused(true, "a payment", |s| {
            prepared(s).payments.push(ZcashPayment {
                address: RECIPIENT.into(),
                zatoshis: 1,
                memo: None,
            })
        });
        refused(true, "another amount", |s| {
            s.view.amount = "0.5".into();
            s.request.amount_str = "0.5".into();
            if let Some(WalletOperation::ShieldTransparent { amount, .. }) = &mut s.view.operation {
                *amount = "0.5".into();
            }
        });
        refused(true, "another fee", |s| prepared(s).fee_zat = 10_000);
        refused(true, "shielded notes spent", |s| {
            prepared(s).shielded_in_zat = 1
        });
        refused(true, "nothing to shield", |s| {
            prepared(s).transparent_in_zat = 0
        });
        refused(true, "named a payment", |s| {
            s.view.operation = Some(WalletOperation::ShieldedPayment { memo: None })
        });
    }
}

mod near_storage_refund_tests {
    use super::*;
    use crate::send::near::PreparedNearFunctionCall;

    const ACCOUNT: &str = "alice.near";
    const TOKEN: &str = "usdt.tether-token.near";

    /// A stored storage refund exactly as `build_token_storage_refund` stores
    /// one: 0.00125 NEAR back, at most 0.0003 NEAR in fees.
    fn refund() -> StoredSend {
        let prepared =
            PreparedPayload::NearFunctionCall(PreparedNearFunctionCall::storage_unregister(
                ACCOUNT,
                [1; 32],
                43,
                TOKEN,
                30_000_000_000_000,
                [2; 32],
                300_000_000_000_000_000_000,
            ));
        let mut stored = StoredSend {
            view: SendArtifact {
                id: "refund".into(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: "wallet".into(),
                chain_id: crate::registry::Chain::Near,
                sender: ACCOUNT.into(),
                recipient: ACCOUNT.into(),
                amount: "0.00125".into(),
                asset: "NEAR".into(),
                symbol: "NEAR".into(),
                staking: None,
                operation: Some(WalletOperation::RefundTokenStorage {
                    contract: TOKEN.into(),
                    refund: "0.00125".into(),
                }),
                created_at: 1.0,
                review_digest: String::new(),
                review: SendArtifactReview {
                    network_fee: Some(NetworkFee {
                        amount: "0.0003".into(),
                        bound: FeeBound::AtMost,
                        value: None,
                    }),
                    ..SendArtifactReview::default()
                },
                prepared_fields: Vec::new(),
                signing_payload_hex: String::new(),
                signed_payload: None,
                transaction_hash: None,
                attempts: vec![],
                selected_endpoints: vec![],
                memo: None,
                additional_payments: Vec::new(),
            },
            request: crate::send::SendExecutionRequest {
                chain_id: crate::registry::Chain::Near,
                wallet_id: "wallet".into(),
                password: None,
                to_address: ACCOUNT.into(),
                amount_str: "0.00125".into(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: Some("0.0003".into()),
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            },
            prepared,
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: vec![],
        };
        reseal(&mut stored);
        stored
    }

    /// What a tamperer with the database would do after an edit: make the
    /// stored artifact consistent with itself again.
    fn call(stored: &mut StoredSend) -> &mut PreparedNearFunctionCall {
        match &mut stored.prepared {
            PreparedPayload::NearFunctionCall(prepared) => prepared,
            _ => unreachable!(),
        }
    }

    /// A storage refund signs exactly the reviewed call: the account
    /// unregistering itself from the token it names, without `force`, with one
    /// yoctoNEAR, its deposit coming back to it. Any other call under its name,
    /// even one consistent with itself, is refused.
    #[test]
    fn only_the_reviewed_unregistration_is_signed() {
        refund().validate().unwrap();
        let tampers: Vec<(&str, Box<dyn Fn(&mut StoredSend)>)> = vec![
            (
                "force",
                Box::new(|s| call(s).args = br#"{"force":true}"#.to_vec()),
            ),
            ("no yoctoNEAR", Box::new(|s| call(s).deposit = 0)),
            (
                "another contract",
                Box::new(|s| call(s).receiver = "wrap.near".into()),
            ),
            (
                "another method",
                Box::new(|s| call(s).method = "storage_withdraw".into()),
            ),
            ("another fee", Box::new(|s| call(s).fee_budget = 1)),
            (
                "another refund",
                Box::new(|s| {
                    s.view.amount = "1".into();
                    s.request.amount_str = "1".into();
                }),
            ),
            (
                "another recipient",
                Box::new(|s| {
                    s.view.recipient = "bob.near".into();
                    s.request.to_address = "bob.near".into();
                }),
            ),
        ];
        for (what, tamper) in tampers {
            let mut stored = refund();
            tamper(&mut stored);
            reseal(&mut stored);
            let error = stored.validate().unwrap_err().to_string();
            assert!(error.contains("operation was altered"), "{what}: {error}");
        }
        // A NEAR call with its operation dropped is no staking and no
        // operation: refused, however consistent.
        let mut stored = refund();
        stored.view.operation = None;
        reseal(&mut stored);
        assert!(stored.validate().is_err());
    }
}

mod exact_amount_tests {
    use super::PreparedPayload;

    /// Every big integer a prepared payload stores is an exact decimal
    /// string, which a JSON reader keeps whole, and reads back as written.
    #[test]
    fn prepared_big_integers_are_exact_strings() {
        let yocto = 10u128.pow(24) + 1;
        let near = PreparedPayload::Near {
            public_key: [1; 32],
            nonce: 7,
            block_hash: [2; 32],
            amount: yocto,
            token_contract: Some("usdt.near".into()),
            fee_budget: yocto + 1,
            registration_deposit: Some(yocto + 2),
        };
        let json = serde_json::to_value(&near).unwrap();
        let fields = &json["Near"];
        assert_eq!(fields["amount"], yocto.to_string());
        assert_eq!(fields["fee_budget"], (yocto + 1).to_string());
        assert_eq!(fields["registration_deposit"], (yocto + 2).to_string());
        let read: PreparedPayload = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), json);

        let unregistered = PreparedPayload::Near {
            public_key: [1; 32],
            nonce: 7,
            block_hash: [2; 32],
            amount: 1,
            token_contract: None,
            fee_budget: 1,
            registration_deposit: None,
        };
        let json = serde_json::to_value(&unregistered).unwrap();
        assert!(json["Near"]["registration_deposit"].is_null());
        assert!(serde_json::from_value::<PreparedPayload>(json).is_ok());
    }
}

mod monero_tests {
    use super::*;
    use crate::send::monero_local::{MoneroPayment, PreparedMoneroTransaction};

    const SENDER: &str = "48ZFsbBKZAnN9Tyw7XsCakJ4dBxBpaD3wa9Az6V5ZwAK99kYQzcgckSNVv5iZhMp8o37fhNzY7eM2ERGoTWr4B282s4mcDi";
    const FIRST: &str = "44AFFq5kSiGBoZ4NMDwYtN18obc8AemS33DBLWs3H7otXft3XjrpDtQGv7SqSsaBYBb98uNbr2VBBEt7f2wfn3RVGQBEP3A";
    const SECOND: &str = "429voCDUEW1bda8A6Y4zrMNaveaPDBaDz2oi8GqUtA53Dv9dhVnsDbHEC9WEXFdhsL5rm9Vzp1SRvhwFGHSKVc4WTLzdFYo";

    /// A stored Monero send as `store_prepared_send` stores one: 0.3 XMR
    /// and 0.05 XMR to two recipients from account 2, at an exact fee.
    fn stored() -> StoredSend {
        let further = vec![crate::send::SendPayment {
            address: SECOND.into(),
            amount: "0.05".into(),
            memo: None,
        }];
        let mut stored = StoredSend {
            view: SendArtifact {
                id: "xmr".into(),
                revision: 0,
                stage: SendStage::Prepared,
                wallet_id: "wallet".into(),
                chain_id: crate::registry::Chain::Monero,
                sender: SENDER.into(),
                recipient: FIRST.into(),
                amount: "0.3".into(),
                asset: "XMR".into(),
                symbol: "XMR".into(),
                staking: None,
                operation: None,
                created_at: 1.0,
                review_digest: String::new(),
                review: SendArtifactReview {
                    network_fee: Some(NetworkFee {
                        amount: "0.0001".into(),
                        bound: FeeBound::Exact,
                        value: None,
                    }),
                    ..SendArtifactReview::default()
                },
                prepared_fields: Vec::new(),
                signing_payload_hex: String::new(),
                signed_payload: None,
                transaction_hash: None,
                attempts: vec![],
                selected_endpoints: vec![],
                memo: None,
                additional_payments: further.clone(),
            },
            request: crate::send::SendExecutionRequest {
                chain_id: crate::registry::Chain::Monero,
                wallet_id: "wallet".into(),
                password: None,
                to_address: FIRST.into(),
                amount_str: "0.3".into(),
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: None,
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: further,
                fee_priority: Some(crate::send::FeePriority::Fast),
            },
            prepared: PreparedPayload::Monero(PreparedMoneroTransaction {
                sender: SENDER.into(),
                account: 2,
                payments: vec![
                    MoneroPayment {
                        address: FIRST.into(),
                        amount: 300_000_000_000,
                    },
                    MoneroPayment {
                        address: SECOND.into(),
                        amount: 50_000_000_000,
                    },
                ],
                fee: 100_000_000,
                input_key_images: vec!["11".repeat(32)],
                encrypted_plan: "{}".into(),
            }),
            submission: None,
            signed_digest: None,
            substrate_verified_through: None,
            icp_staking_receipts: vec![],
        };
        reseal(&mut stored);
        stored
    }

    fn prepared(stored: &mut StoredSend) -> &mut PreparedMoneroTransaction {
        match &mut stored.prepared {
            PreparedPayload::Monero(prepared) => prepared,
            _ => unreachable!(),
        }
    }

    /// A Monero send signs only what was reviewed: each recipient and
    /// amount in order and the exact fee. A plan that pays otherwise, even
    /// one consistent with itself, is refused.
    #[test]
    fn only_the_reviewed_monero_payments_are_signed() {
        stored().validate().unwrap();
        let tampers: Vec<(&str, Box<dyn Fn(&mut StoredSend)>)> = vec![
            (
                "another amount",
                Box::new(|s| prepared(s).payments[0].amount += 1),
            ),
            (
                "recipients swapped",
                Box::new(|s| prepared(s).payments.swap(0, 1)),
            ),
            (
                "a recipient dropped",
                Box::new(|s| {
                    prepared(s).payments.pop();
                }),
            ),
            (
                "a recipient added",
                Box::new(|s| {
                    prepared(s).payments.push(MoneroPayment {
                        address: SENDER.into(),
                        amount: 1,
                    })
                }),
            ),
            ("another fee", Box::new(|s| prepared(s).fee += 1)),
            (
                "an estimated fee",
                Box::new(|s| {
                    s.view.review.network_fee.as_mut().unwrap().bound = FeeBound::Estimate
                }),
            ),
            (
                "another sender",
                Box::new(|s| prepared(s).sender = FIRST.into()),
            ),
        ];
        for (what, tamper) in tampers {
            let mut stored = stored();
            tamper(&mut stored);
            reseal(&mut stored);
            let error = stored.validate().unwrap_err().to_string();
            assert!(error.contains("altered"), "{what}: {error}");
        }
    }
}
