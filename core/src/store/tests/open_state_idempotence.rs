use crate::service::WalletService;
use crate::store::state::StateCommand;

fn tmp_db() -> crate::test_support::TempPath {
    crate::test_support::temp_path("spectra-open-idem.sqlite")
}

/// A second `open_state` must not discard state written since the first.
/// The app calls it from a launch reload that races user actions.
#[tokio::test]
async fn reopening_does_not_revert_newer_writes() {
    let service = WalletService::new(Vec::new()).expect("service");
    let scratch = tmp_db();
    let db = scratch.string();
    service.opened(db.clone()).await.expect("open");

    service
        .apply_state_command(StateCommand::SetAppSetting {
            update: crate::store::state::AppSettingUpdate::FiatCurrency {
                value: crate::store::state::FiatCurrency::Eur,
            },
        })
        .await
        .expect("apply");

    let reopened = service.opened(db.clone()).await.expect("reopen");
    assert_eq!(
        reopened.settings.fiat_currency,
        crate::store::state::FiatCurrency::Eur
    );
}

/// A different database is a genuine open, and does replace the state.
#[tokio::test]
async fn opening_a_different_database_replaces_the_state() {
    let service = WalletService::new(Vec::new()).expect("service");
    let scratch = tmp_db();
    let first = scratch.string();
    service.opened(first.clone()).await.expect("open");
    service
        .apply_state_command(StateCommand::SetAppSetting {
            update: crate::store::state::AppSettingUpdate::FiatCurrency {
                value: crate::store::state::FiatCurrency::Eur,
            },
        })
        .await
        .expect("apply");

    let second = format!("{first}.other");
    let switched = service.opened(second.clone()).await.expect("open other");
    assert_eq!(
        switched.settings.fiat_currency,
        crate::store::state::FiatCurrency::Usd
    );
}
