use crate::service::WalletService;
use crate::store::state::StateCommand;

#[tokio::test]
async fn unpinning_an_unpinned_asset_emits_nothing() {
    let service = WalletService::new(Vec::new()).expect("service");
    let command = || StateCommand::SetDashboardAssetPinned {
        token_id: "bitcoin".into(),
        is_pinned: false,
    };
    let first = service.apply_state_command(command()).await.expect("apply");
    assert_eq!(first.events.len(), 1);
    let second = service.apply_state_command(command()).await.expect("apply");
    assert!(
        second.events.is_empty(),
        "unpinning what is not pinned is a no-op"
    );
}

#[tokio::test]
async fn unpinning_every_asset_stays_empty_after_reopening_and_reset_restores_defaults() {
    let path = std::env::temp_dir()
        .join(format!("pins-{}.sqlite", crate::store::new_id()))
        .to_string_lossy()
        .into_owned();
    let service = WalletService::new(Vec::new()).expect("service");
    let state = service.opened(path.clone()).await.expect("open");
    let defaults = vec!["bitcoin", "ethereum", "tether", "usd-coin"];
    assert_eq!(state.settings.pinned_dashboard_assets(), defaults);
    for token_id in &defaults {
        let transition = service
            .apply_state_command(StateCommand::SetDashboardAssetPinned {
                token_id: (*token_id).into(),
                is_pinned: false,
            })
            .await
            .expect("unpin");
        assert_eq!(transition.events.len(), 1);
    }
    let reopened = WalletService::new(Vec::new()).expect("service");
    let state = reopened.opened(path).await.expect("reopen");
    assert!(state.settings.pinned_dashboard_assets().is_empty());
    assert!(
        reopened
            .dashboard_pins()
            .await
            .expect("pins")
            .options
            .iter()
            .all(|option| !option.is_pinned)
    );
    assert!(
        reopened
            .portfolio_snapshot()
            .await
            .expect("portfolio")
            .groups
            .is_empty()
    );

    let reset = reopened
        .apply_state_command(StateCommand::ResetPinnedDashboardAssets)
        .await
        .expect("reset");
    assert_eq!(reset.state.settings.pinned_dashboard_assets(), defaults);
    assert_eq!(reset.events.len(), 1);
    let unpinned = reopened
        .apply_state_command(StateCommand::SetDashboardAssetPinned {
            token_id: "bitcoin".into(),
            is_pinned: false,
        })
        .await
        .expect("unpin");
    assert_eq!(
        unpinned.state.settings.pinned_dashboard_assets(),
        ["ethereum", "tether", "usd-coin"]
    );
    let reset = reopened
        .reset_data(vec![
            crate::store::state::ResetScope::DashboardCustomization,
        ])
        .await
        .expect("reset dashboard");
    assert_eq!(reset.state.settings.pinned_dashboard_assets(), defaults);
}

/// Pinning or unpinning one asset starts from the saved selection and each
/// option says whether it is pinned now.
#[tokio::test]
async fn one_asset_is_pinned_against_the_set_the_dashboard_shows() {
    let service = WalletService::new(Vec::new()).expect("service");
    async fn stored_pins(service: &WalletService) -> Vec<String> {
        service
            .app_state()
            .await
            .settings
            .pinned_dashboard_token_ids
    }
    let is_pinned = |options: &[crate::store::wallet_domain::DashboardPinOption], id: &str| {
        options
            .iter()
            .find(|option| option.token_id == id)
            .map(|option| option.is_pinned)
    };
    let options = service.dashboard_pins().await.expect("pins").options;
    assert_eq!(is_pinned(&options, "bitcoin"), Some(true));
    assert_eq!(is_pinned(&options, "solana"), Some(false));

    service
        .apply_state_command(StateCommand::SetDashboardAssetPinned {
            token_id: "bitcoin".into(),
            is_pinned: false,
        })
        .await
        .expect("unpin");
    assert_eq!(
        stored_pins(&service).await,
        vec!["ethereum", "tether", "usd-coin"]
    );

    service
        .apply_state_command(StateCommand::SetDashboardAssetPinned {
            token_id: " solana ".into(),
            is_pinned: true,
        })
        .await
        .expect("pin");
    assert_eq!(
        stored_pins(&service).await,
        vec!["ethereum", "tether", "usd-coin", "solana"]
    );
    let options = service.dashboard_pins().await.expect("pins").options;
    assert_eq!(is_pinned(&options, "bitcoin"), Some(false));
    assert_eq!(is_pinned(&options, "solana"), Some(true));

    let refused = service
        .apply_state_command(StateCommand::SetDashboardAssetPinned {
            token_id: "no-such-token".into(),
            is_pinned: true,
        })
        .await;
    assert!(refused.is_err(), "an unknown asset is not pinned");
}

const LOOKALIKE: &str = "0x1111111111111111111111111111111111111111";

/// A custom token on two networks, both named `ETH` like Ethereum's coin.
async fn add_lookalikes(service: &WalletService) {
    use crate::registry::Chain;
    for chain in [Chain::Ethereum, Chain::Base] {
        service
            .apply_state_command(StateCommand::AddCustomToken {
                standard: None,
                chain_id: chain,
                symbol: "ETH".into(),
                name: "Lookalike".into(),
                contract: LOOKALIKE.into(),
                coingecko_id: String::new(),
                coinpaprika_id: String::new(),
                decimals: Some(18),
            })
            .await
            .expect("token");
    }
}

fn token_ids(options: &[crate::store::wallet_domain::DashboardPinOption]) -> Vec<String> {
    options
        .iter()
        .map(|option| option.token_id.clone())
        .collect()
}

/// The pins come in pin order; every option, pinned or not, by symbol then
/// token id, so pinning moves no option.
#[tokio::test]
async fn pins_keep_pin_order_and_options_keep_symbol_order() {
    let service = WalletService::new(Vec::new()).expect("service");
    add_lookalikes(&service).await;
    let before = service.dashboard_pins().await.expect("pins");
    assert_eq!(
        token_ids(&before.pinned),
        ["bitcoin", "ethereum", "tether", "usd-coin"]
    );
    let order: Vec<_> = before
        .options
        .iter()
        .map(|option| (option.symbol.as_str(), option.token_id.as_str()))
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted);
    let eth: Vec<_> = order
        .iter()
        .filter(|(symbol, _)| *symbol == "ETH")
        .map(|(_, token_id)| token_id.to_string())
        .collect();
    assert_eq!(
        eth,
        [
            format!("custom:base:erc-20:{LOOKALIKE}"),
            format!("custom:ethereum:erc-20:{LOOKALIKE}"),
            "ethereum".to_string(),
        ]
    );

    service
        .apply_state_command(StateCommand::SetDashboardAssetPinned {
            token_id: "solana".into(),
            is_pinned: true,
        })
        .await
        .expect("pin");
    let after = service.dashboard_pins().await.expect("pins");
    assert_eq!(
        token_ids(&after.pinned),
        ["bitcoin", "ethereum", "tether", "usd-coin", "solana"]
    );
    assert_eq!(token_ids(&after.options), token_ids(&before.options));
}

/// A catalog asset's pin covers every network it is on, so it names none; a
/// custom token's names its network and contract.
#[tokio::test]
async fn only_a_custom_token_names_where_it_lives() {
    let service = WalletService::new(Vec::new()).expect("service");
    add_lookalikes(&service).await;
    let options = service.dashboard_pins().await.expect("pins").options;
    let subtitle = |id: &str| {
        options
            .iter()
            .find(|option| option.token_id == id)
            .map(|option| option.subtitle.clone())
    };
    assert_eq!(subtitle("usd-coin"), Some(None));
    assert_eq!(
        subtitle(&format!("custom:base:erc-20:{LOOKALIKE}")),
        Some(Some(format!("Base · {LOOKALIKE}")))
    );
}

fn move_pin(token_id: &str, before: Option<&str>) -> StateCommand {
    StateCommand::MoveDashboardAssetPin {
        token_id: token_id.into(),
        before: before.map(Into::into),
    }
}

/// A pin moves before another pin or to the end, and a move that changes
/// nothing reports nothing.
#[tokio::test]
async fn a_pin_moves_before_another_or_to_the_end() {
    let service = WalletService::new(Vec::new()).expect("service");
    let moved = service
        .apply_state_command(move_pin(" usd-coin ", Some("bitcoin")))
        .await
        .expect("move");
    assert_eq!(moved.events.len(), 1);
    assert_eq!(
        moved.state.settings.pinned_dashboard_assets(),
        ["usd-coin", "bitcoin", "ethereum", "tether"]
    );
    let moved = service
        .apply_state_command(move_pin("bitcoin", None))
        .await
        .expect("move");
    assert_eq!(
        moved.state.settings.pinned_dashboard_assets(),
        ["usd-coin", "ethereum", "tether", "bitcoin"]
    );
    for unchanged in [
        move_pin("bitcoin", None),
        move_pin("ethereum", Some("tether")),
        move_pin("tether", Some("tether")),
    ] {
        let transition = service.apply_state_command(unchanged).await.expect("move");
        assert!(transition.events.is_empty(), "{:?}", transition.events);
    }
}

/// Only a pin moves, and only before a pin; a refusal leaves the order.
#[tokio::test]
async fn a_move_naming_an_unpinned_asset_is_refused() {
    let service = WalletService::new(Vec::new()).expect("service");
    let before = service.app_state().await.settings.pinned_dashboard_assets();
    for refused in [
        move_pin("solana", None),
        move_pin("bitcoin", Some("solana")),
    ] {
        let error = service
            .apply_state_command(refused)
            .await
            .expect_err("not pinned");
        assert!(
            matches!(error, crate::error::SpectraBridgeError::InvalidInput { .. }),
            "{error:?}"
        );
        assert_eq!(error.to_string(), "not a pinned token ID: solana");
    }
    assert_eq!(
        service.app_state().await.settings.pinned_dashboard_assets(),
        before
    );
}

/// A saved pin whose asset is gone is not listed, and a move before a listed
/// pin still lands right before it.
#[tokio::test]
async fn a_pin_whose_asset_is_gone_is_not_listed() {
    use crate::registry::Chain;
    let service = WalletService::new(Vec::new()).expect("service");
    add_lookalikes(&service).await;
    let custom = format!("custom:base:erc-20:{LOOKALIKE}");
    for command in [
        StateCommand::SetDashboardAssetPinned {
            token_id: custom.clone(),
            is_pinned: true,
        },
        move_pin(&custom, Some("ethereum")),
        StateCommand::RemoveCustomToken {
            chain_id: Chain::Base,
            contract: LOOKALIKE.into(),
        },
        move_pin("tether", Some("ethereum")),
    ] {
        service.apply_state_command(command).await.expect("apply");
    }
    let pins = service.dashboard_pins().await.expect("pins");
    assert_eq!(
        token_ids(&pins.pinned),
        ["bitcoin", "tether", "ethereum", "usd-coin"]
    );
}

/// A pin names a token id. A ticker such as `ETH`, which several assets
/// share, and a test network's coin, which has no dashboard row, are refused
/// by name, and the saved pins stay as they were.
#[tokio::test]
async fn a_ticker_or_a_testnet_coin_is_not_pinned_and_the_saved_pins_stay() {
    use crate::registry::Chain;
    let service = WalletService::new(Vec::new()).expect("service");
    let before = service.app_state().await.settings.pinned_dashboard_assets();
    let testnet = crate::catalog::tokens::list_token_deployments(Some(Chain::EthereumSepolia))
        .into_iter()
        .find(|token| token.is_native())
        .expect("Sepolia's coin")
        .token_id;
    for refused in ["ETH".to_string(), testnet] {
        let error = service
            .apply_state_command(StateCommand::SetDashboardAssetPinned {
                token_id: refused.clone(),
                is_pinned: true,
            })
            .await
            .expect_err("not a pinnable token id");
        assert!(
            matches!(error, crate::error::SpectraBridgeError::InvalidInput { .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("unknown or unpinnable token ID: {refused}")
        );
        assert_eq!(
            service.app_state().await.settings.pinned_dashboard_assets(),
            before
        );
    }
}
