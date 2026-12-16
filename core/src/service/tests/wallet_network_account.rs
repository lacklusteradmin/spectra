//! The parts of a network account core computes rather than reads.

use super::*;

fn xrp(exists: bool, balance_drops: u64, owner_count: u64) -> NetworkAccount {
    xrp_reserve_account(
        &crate::api::xrpl_json_rpc::XrpReserveState {
            exists,
            balance_drops,
            owner_count,
            reserve_base: 1_000_000,
            reserve_increment: 200_000,
        },
        6,
    )
}

/// XRP: one base reserve and an increment per owned object; what is above
/// both is spendable.
#[test]
fn an_xrp_reserve_is_its_base_and_an_increment_per_object() {
    // 25 XRP held, 1 XRP base, 3 objects at 0.2 XRP.
    assert_eq!(
        xrp(true, 25_000_000, 3),
        NetworkAccount::Reserve {
            exists: true,
            balance: "25".into(),
            base_reserve: "1".into(),
            owned_objects: 3,
            object_reserve: "0.6".into(),
            total_reserve: "1.6".into(),
            spendable: "23.4".into(),
        }
    );
}

/// A Stellar account as Horizon holds it, with 0.5 XLM base reserves.
fn stellar(
    native_stroops: i64,
    native_selling_liabilities: i64,
    (subentries, sponsoring, sponsored): (u64, u64, u64),
    account_sponsored: bool,
) -> Result<NetworkAccount, crate::api::error::ApiError> {
    stellar_reserve_account(
        Some(&crate::api::horizon::StellarAccountState {
            native_stroops,
            native_selling_liabilities,
            sequence: 1,
            subentries,
            sponsoring,
            sponsored,
            account_sponsored,
            trustlines: Vec::new(),
        }),
        5_000_000,
        7,
    )
}

/// The reserve and spendable lines the page shows.
fn reserve(account: NetworkAccount) -> (String, u64, String, String) {
    match account {
        NetworkAccount::Reserve {
            base_reserve,
            owned_objects,
            total_reserve,
            spendable,
            ..
        } => (base_reserve, owned_objects, total_reserve, spendable),
        _ => unreachable!(),
    }
}

/// Stellar: two base reserves, then one per subentry and sponsoring, less
/// one per sponsored entry (CAP-33); an account below its reserve spends
/// nothing rather than a negative amount, and a sponsored account's own
/// entry holds none of its reserve.
#[test]
fn a_stellar_reserve_counts_sponsorships() {
    // Two trust lines, sponsoring one entry, one sponsored for it.
    assert_eq!(
        reserve(stellar(15_000_000, 0, (2, 1, 1), false).unwrap()),
        ("1".into(), 2, "2".into(), "0".into())
    );
    // A sponsored account with nothing else spends all it holds.
    assert_eq!(
        reserve(stellar(15_000_000, 0, (0, 0, 2), true).unwrap()),
        ("0".into(), 0, "0".into(), "1.5".into())
    );
    // A node claiming more sponsored entries than the account has is
    // refused rather than read as a smaller reserve.
    assert!(matches!(
        stellar(15_000_000, 0, (0, 0, 3), true),
        Err(crate::api::error::ApiError::Decode(_))
    ));
}

/// Stellar: what the account's open offers sell from its lumens is not
/// spendable either, as stellar-core's available balance keeps it (before,
/// the page showed the balance above the reserve alone).
#[test]
fn a_stellar_account_spends_nothing_its_offers_sell() {
    // 20 XLM, an offer among its three subentries selling 12.5 of them.
    assert_eq!(
        reserve(stellar(200_000_000, 125_000_000, (3, 0, 0), false).unwrap()),
        ("1".into(), 3, "2.5".into(), "5".into())
    );
    // Offers selling all above the reserve leave nothing.
    assert_eq!(
        reserve(stellar(200_000_000, 175_000_000, (3, 0, 0), false).unwrap()),
        ("1".into(), 3, "2.5".into(), "0".into())
    );
}

/// An account the network has not created holds nothing and is still told
/// what creates it.
#[test]
fn a_missing_account_reports_its_base_reserve() {
    for (account, base) in [
        (xrp(false, 0, 0), "1"),
        (stellar_reserve_account(None, 5_000_000, 7).unwrap(), "1"),
    ] {
        let NetworkAccount::Reserve {
            exists,
            base_reserve,
            spendable,
            ..
        } = account
        else {
            unreachable!()
        };
        assert!(!exists);
        assert_eq!(base_reserve, base);
        assert_eq!(spendable, "0");
    }
}

/// Tron: the transfer whose burn the page states is sized as one built now,
/// under a block of today's height and time, not at a fixed early time
/// whose varints are shorter.
#[test]
fn a_tron_transfer_is_sized_as_one_built_now() {
    const ADDRESS: &str = "TJRabPrwbZy45sbavfcjinPJC18kjpRTv8";
    let now = (crate::store::now_unix() * 1000.0) as u64;
    let number = 66_000_000u64;
    let mut id = [0x7c; 32];
    id[..8].copy_from_slice(&number.to_be_bytes());
    let built = crate::send::tron::prepare_transfer(
        ADDRESS,
        crate::send::tron::Transfer::Native {
            to: ADDRESS,
            amount: 1,
        },
        crate::api::tron_http::BlockReference {
            number,
            id,
            timestamp_ms: now,
        },
    )
    .unwrap();
    assert_eq!(
        tron_transfer_bytes(ADDRESS, now).unwrap(),
        built.bandwidth_bytes().unwrap()
    );
}

/// Tron: what the page says a token transfer usually burns follows the
/// network's energy price, a typical transfer's 64,285 energy at it; the
/// most it may burn is its fee limit whatever the price.
#[test]
fn a_tron_token_transfer_burn_follows_the_energy_price() {
    let burns = |energy_price_sun: u64| {
        let resources = crate::api::tron_http::TronAccountResources {
            activated: true,
            free_bandwidth_limit: 600,
            free_bandwidth_used: 0,
            staked_bandwidth_limit: 0,
            staked_bandwidth_used: 0,
            energy_limit: 0,
            energy_used: 0,
            bandwidth_price_sun: 1_000,
            energy_price_sun,
        };
        let NetworkAccount::Tron {
            token_transfer_burn,
            token_transfer_ceiling,
            ..
        } = tron_account(&resources, 268, 6)
        else {
            unreachable!()
        };
        (token_transfer_burn, token_transfer_ceiling)
    };
    assert_eq!(burns(100), ("6.4285".to_string(), "100".to_string()));
    assert_eq!(burns(210), ("13.49985".to_string(), "100".to_string()));
}

#[test]
fn ton_states_and_contracts_take_their_wallet_names() {
    assert_eq!(ton_account_state("active"), Some(TonAccountState::Active));
    for state in ["uninitialized", "uninit", "nonexist"] {
        assert_eq!(
            ton_account_state(state),
            Some(TonAccountState::Uninitialized)
        );
    }
    assert_eq!(ton_account_state("frozen"), Some(TonAccountState::Frozen));
    assert_eq!(ton_account_state("deleted"), None);
    assert_eq!(ton_contract_name("wallet v5 r1".into()), "W5");
    assert_eq!(ton_contract_name("wallet v4 r2".into()), "v4R2");
    assert_eq!(ton_contract_name("wallet v3 r2".into()), "wallet v3 r2");
}

#[test]
fn only_networks_that_keep_more_than_a_balance_have_an_account() {
    let wallet = |chain, address: &str| {
        crate::store::state::WalletState::single_address("w", "W", chain, address, None, false)
    };
    for chain in [
        Chain::Tron,
        Chain::Xrp,
        Chain::Stellar,
        Chain::Ton,
        Chain::Polkadot,
        Chain::Bittensor,
        Chain::Near,
    ] {
        assert!(has_network_account(&wallet(chain, "address")), "{chain}");
    }
    for chain in [Chain::Bitcoin, Chain::Ethereum, Chain::Solana, Chain::Sui] {
        assert!(!has_network_account(&wallet(chain, "address")), "{chain}");
    }
    // Cardano: a base address names its stake key; a raw key's enterprise
    // address names none.
    assert!(has_network_account(&wallet(
        Chain::Cardano,
        "addr1qy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7sh927ysx5sftuw0dlft05dz3c7revpf7jx0xnlcjz3g69mq4afdhv"
    )));
    assert!(has_network_account(&wallet(
        Chain::CardanoPreprod,
        "addr_test1qq8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7sh927ysx5sftuw0dlft05dz3c7revpf7jx0xnlcjz3g69mqkt5dmn"
    )));
    assert!(!has_network_account(&wallet(
        Chain::Cardano,
        "addr1vy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7ss7lxrqp"
    )));
}
