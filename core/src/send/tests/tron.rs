//! What a TRX or TRC-20 transfer burns by java-tron's resource rules, and
//! the most TRX a balance sends with it.
use super::*;
use crate::api::tron_http::{TokenCall, TronAccountResources, TronPermissions, TronTransferCosts};
use crate::registry::Chain;

const OWNER: &str = "TJRabPrwbZy45sbavfcjinPJC18kjpRTv8";
const RECIPIENT: &str = "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7";
/// A transaction's size in bandwidth points, for the rules that take one.
const BYTES: u64 = 268;

/// An account at mainnet's prices (1,000 sun a bandwidth point, 100 sun an
/// energy unit, 0.1 TRX burned for creating an account's bandwidth, 1 TRX to
/// activate it) with nothing staked and its free bandwidth spent, paying a
/// recipient on the network.
fn costs(balance_sun: u64) -> TronTransferCosts {
    TronTransferCosts {
        balance_sun,
        permissions: TronPermissions::single(OWNER),
        resources: TronAccountResources {
            activated: true,
            free_bandwidth_limit: 600,
            free_bandwidth_used: 600,
            staked_bandwidth_limit: 0,
            staked_bandwidth_used: 0,
            energy_limit: 0,
            energy_used: 0,
            bandwidth_price_sun: 1_000,
            energy_price_sun: 100,
        },
        recipient_activated: Some(true),
        create_account_fee_sun: 100_000,
        create_account_bandwidth_rate: 1,
        activation_fee_sun: 1_000_000,
        token_call: None,
    }
}

/// A TRX transfer of `amount` from the owner, as a build would size it.
fn size(amount: u64) -> Result<u64, SendError> {
    measure(
        OWNER,
        Transfer::Native {
            to: RECIPIENT,
            amount,
        },
        0,
        1_765_000_000_000,
    )
}

/// One source pays for a transaction's bandwidth whole: staked bandwidth,
/// else free bandwidth, else every point is burned, even where the two
/// together would cover it.
#[test]
fn bandwidth_is_paid_whole_by_one_source_or_burned() {
    let with = |free_left: u64, staked_left: u64| {
        let mut costs = costs(0);
        costs.resources.free_bandwidth_used = 600 - free_left;
        costs.resources.staked_bandwidth_limit = staked_left;
        bandwidth_burn(&costs, BYTES).unwrap()
    };
    assert_eq!(with(BYTES, 0), 0);
    assert_eq!(with(0, BYTES), 0);
    assert_eq!(with(BYTES - 1, BYTES - 1), BYTES * 1_000);
    assert_eq!(with(0, 0), BYTES * 1_000);
}

/// What a transaction burns once the network's shared pool of free
/// bandwidth is spent is told exactly where free bandwidth alone pays for
/// it: not where staked bandwidth does, nor where every point is burned
/// anyway. A TRX transfer priced as creating its recipient rests on no free
/// bandwidth, nor does one with none named whose creation costs more than
/// the bandwidth.
#[test]
fn the_burn_once_the_shared_free_bandwidth_is_spent_is_told_where_free_bandwidth_pays() {
    let with = |free_left: u64, staked_left: u64| {
        let mut costs = costs(0);
        costs.resources.free_bandwidth_used = 600 - free_left;
        costs.resources.staked_bandwidth_limit = staked_left;
        (
            bandwidth_burn(&costs, BYTES).unwrap(),
            bandwidth_burn_if_pool_spent(&costs, BYTES).unwrap(),
        )
    };
    assert_eq!(with(BYTES, 0), (0, Some(BYTES * 1_000)));
    assert_eq!(with(BYTES, BYTES), (0, None));
    assert_eq!(with(0, BYTES), (0, None));
    assert_eq!(with(BYTES - 1, BYTES - 1), (BYTES * 1_000, None));

    let mut free = costs(0);
    free.resources.free_bandwidth_used = 0;
    assert_eq!(
        native_burn_if_pool_spent(&free, BYTES).unwrap(),
        Some(BYTES * 1_000)
    );
    free.recipient_activated = Some(false);
    assert_eq!(native_burn_if_pool_spent(&free, BYTES).unwrap(), None);
    free.recipient_activated = None;
    assert_eq!(native_burn_if_pool_spent(&free, BYTES).unwrap(), None);
    // Bandwidth dearer than creating an account: with none named, the
    // recipient on the network would be the costlier once the pool is spent.
    free.resources.bandwidth_price_sun = 10_000;
    assert_eq!(
        native_burn_if_pool_spent(&free, BYTES).unwrap(),
        Some(BYTES * 10_000)
    );
}

/// A transfer that creates its recipient's account burns the activation fee
/// and, unless staked bandwidth pays for the creation, the account-creation
/// fee in place of its bandwidth; free bandwidth pays for neither. With no
/// recipient named, the costlier of the two recipients is priced.
#[test]
fn a_new_recipient_costs_its_activation_and_free_bandwidth_does_not_pay_for_it() {
    let mut free = costs(0);
    free.resources.free_bandwidth_used = 0;
    assert_eq!(native_burn(&free, BYTES).unwrap(), 0);
    free.recipient_activated = Some(false);
    assert_eq!(native_burn(&free, BYTES).unwrap(), 1_100_000);
    free.recipient_activated = None;
    assert_eq!(native_burn(&free, BYTES).unwrap(), 1_100_000);

    let mut staked = costs(0);
    staked.recipient_activated = Some(false);
    staked.resources.staked_bandwidth_limit = BYTES;
    assert_eq!(native_burn(&staked, BYTES).unwrap(), 1_000_000);
    staked.create_account_bandwidth_rate = 2;
    assert_eq!(native_burn(&staked, BYTES).unwrap(), 1_100_000);

    // Bandwidth dearer than an account's creation: the recipient on the
    // network is the costlier one.
    let mut dear = costs(0);
    dear.resources.bandwidth_price_sun = 10_000;
    dear.recipient_activated = None;
    assert_eq!(native_burn(&dear, BYTES).unwrap(), BYTES * 10_000);
}

/// The maximum and what its transfer burns are the whole balance, and one
/// sun more does not fit, to a new recipient and to one on the network
/// alike; a balance short of the burn sends nothing.
#[test]
fn the_maximum_with_its_burn_is_the_balance() {
    for recipient in [None, Some(false), Some(true)] {
        let mut costs = costs(10_000_000);
        costs.recipient_activated = recipient;
        let maximum = native_maximum(&costs, size).unwrap();
        let spent = |amount| amount + native_burn(&costs, size(amount).unwrap()).unwrap();
        assert_eq!(spent(maximum), 10_000_000, "{recipient:?}");
        assert!(spent(maximum + 1) > 10_000_000, "{recipient:?}");
    }
    let mut new = costs(10_000_000);
    new.recipient_activated = None;
    assert_eq!(native_maximum(&new, size).unwrap(), 8_900_000);
    new.balance_sun = 1_100_000;
    assert_eq!(native_maximum(&new, size).unwrap(), 0);
}

/// An amount one varint byte longer makes the transfer larger: where the
/// longer transfer's burn leaves too little for the longer amounts, the
/// maximum is the largest of the shorter ones, not the balance less the
/// longer transfer's burn.
#[test]
fn the_maximum_is_exact_across_a_varint_length() {
    let short = size(16_383).unwrap();
    assert!(size(16_384).unwrap() > short);
    let costs = costs(16_383 + short * 1_000 + 500);
    assert_eq!(native_maximum(&costs, size).unwrap(), 16_383);
}

/// A token call that fails, or uses energy worth more than the fee limit
/// lets the transfer burn, is refused: the network would stop it and burn
/// the fee. Energy worth the limit exactly is not.
#[test]
fn a_token_call_that_fails_or_outruns_its_fee_limit_is_refused() {
    let call = |call| {
        let mut costs = costs(0);
        costs.token_call = Some(call);
        token_energy(Chain::Tron, &costs, TRC20_FEE_LIMIT_SUN)
    };
    assert!(
        call(TokenCall::Fails)
            .unwrap_err()
            .to_string()
            .contains("refuses this transfer")
    );
    assert_eq!(
        call(TokenCall::Uses(1_000_001)).unwrap_err().to_string(),
        "This transfer would use energy worth 100.0001 TRX, more than the 100 TRX a token transfer may burn."
    );
    assert_eq!(call(TokenCall::Uses(1_000_000)).unwrap(), 1_000_000);
    let mut free = costs(0);
    free.token_call = Some(TokenCall::Uses(1));
    free.resources.energy_price_sun = 0;
    assert!(token_energy(Chain::Tron, &free, TRC20_FEE_LIMIT_SUN).is_err());
}

/// A token transfer burns the energy its account's own does not cover, at
/// the network's price, and its bandwidth.
#[test]
fn a_token_transfer_burns_the_energy_its_account_lacks_and_its_bandwidth() {
    let mut costs = costs(0);
    costs.resources.energy_limit = 150_000;
    costs.resources.energy_used = 50_000;
    assert_eq!(
        token_burn(&costs, BYTES, 130_285).unwrap(),
        30_285 * 100 + BYTES * 1_000
    );
    assert_eq!(token_burn(&costs, BYTES, 100_000).unwrap(), BYTES * 1_000);
    costs.resources.free_bandwidth_used = 0;
    assert_eq!(token_burn(&costs, BYTES, 100_000).unwrap(), 0);
}
