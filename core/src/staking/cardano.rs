//! Cardano's stake pools and DReps, for the pool and vote pickers.

use crate::api::error::ApiError;
use crate::api::koios::KoiosClient;
use crate::staking::StakingValidator;

/// How many pools, and how many DReps, a picker lists: those with the most
/// stake.
const LISTED: usize = 100;

/// The registered pools with the most active stake, none retiring.
pub(crate) async fn fetch_validators(
    endpoints: Vec<String>,
) -> Result<Vec<StakingValidator>, ApiError> {
    let mut pools: Vec<_> = KoiosClient::new(std::sync::Arc::new(endpoints))
        .fetch_pools()
        .await?
        .into_iter()
        .filter(|pool| !pool.retiring)
        .collect();
    pools.sort_by(|a, b| (b.active_stake, &a.id).cmp(&(a.active_stake, &b.id)));
    Ok(pools
        .into_iter()
        .take(LISTED)
        .map(|pool| StakingValidator {
            display_name: pool
                .ticker
                .clone()
                .unwrap_or_else(|| format!("Pool {}", super::short_id(&pool.id[5..]))),
            identifier: pool.id,
            commission: Some(pool.margin),
            total_stake_smallest_unit: Some(pool.active_stake.to_string()),
            is_active: true,
            tags: vec![],
            min_delegation_smallest_unit: None,
            uptime_pct: None,
            website: None,
            description: None,
        })
        .collect())
}

/// The two predefined DReps, then the registered DReps that vote, with the
/// most voting power.
pub(crate) async fn fetch_vote_delegates(
    endpoints: Vec<String>,
) -> Result<Vec<StakingValidator>, ApiError> {
    let delegate =
        |identifier: &str, display_name: &str, voting_power: Option<u64>| StakingValidator {
            identifier: identifier.into(),
            display_name: display_name.into(),
            commission: None,
            total_stake_smallest_unit: voting_power.map(|power| power.to_string()),
            is_active: true,
            tags: vec![],
            min_delegation_smallest_unit: None,
            uptime_pct: None,
            website: None,
            description: None,
        };
    let dreps = KoiosClient::new(std::sync::Arc::new(endpoints))
        .fetch_dreps(LISTED)
        .await?;
    Ok([
        delegate("drep_always_abstain", "Always Abstain", None),
        delegate("drep_always_no_confidence", "Always No Confidence", None),
    ]
    .into_iter()
    .chain(
        dreps
            .into_iter()
            .filter(|drep| drep.active)
            .take(LISTED)
            .map(|drep| {
                let name = drep
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("DRep {}", super::short_id(&drep.id[5..])));
                delegate(&drep.id, &name, Some(drep.voting_power))
            }),
    )
    .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    async fn koios(answer: impl Fn(&str, &Value) -> Value + Send + Sync + 'static) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let body = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
                ResponseTemplate::new(200).set_body_json(answer(request.url.path(), &body))
            })
            .mount(&server)
            .await;
        server
    }

    /// Koios gives a pool's stake as text: sorted as text, 900 ADA would
    /// outrank 1,000.
    #[tokio::test]
    async fn pools_are_listed_by_active_stake_without_those_retiring() {
        let server = koios(|path, _| {
            assert_eq!(path, "/pool_list");
            json!([
                {"pool_id_bech32": "pool1aaaaaaaaaa", "ticker": "SMALL", "margin": 0.01,
                    "fixed_cost": "170000000", "active_stake": "900000000", "retiring_epoch": null},
                {"pool_id_bech32": "pool1bbbbbbbbbb", "ticker": null, "margin": 0.02,
                    "fixed_cost": "170000000", "active_stake": "1000000000", "retiring_epoch": null},
                {"pool_id_bech32": "pool1cccccccccc", "ticker": "GONE", "margin": 0.0,
                    "fixed_cost": "170000000", "active_stake": "5000000000", "retiring_epoch": 700},
            ])
        })
        .await;
        let pools = fetch_validators(vec![server.uri()]).await.unwrap();
        let listed: Vec<(&str, &str, Option<f64>)> = pools
            .iter()
            .map(|pool| {
                (
                    pool.identifier.as_str(),
                    pool.display_name.as_str(),
                    pool.commission,
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                ("pool1bbbbbbbbbb", "Pool bbbbbbbb", Some(0.02)),
                ("pool1aaaaaaaaaa", "SMALL", Some(0.01)),
            ]
        );
    }

    /// The predefined DReps first; then the DReps that vote, by voting
    /// power, named by their metadata where it names them.
    #[tokio::test]
    async fn the_predefined_dreps_come_first_then_active_dreps_by_power() {
        let server = koios(|path, body| match path {
            "/drep_list" => json!([{"drep_id": "drep1low"}, {"drep_id": "drep1idle"},
                {"drep_id": "drep1high"}]),
            "/drep_info" => {
                assert_eq!(
                    body["_drep_ids"],
                    json!(["drep1low", "drep1idle", "drep1high"])
                );
                json!([
                    {"drep_id": "drep1low", "active": true, "amount": "900"},
                    {"drep_id": "drep1idle", "active": false, "amount": "5000"},
                    {"drep_id": "drep1high", "active": true, "amount": "1000"},
                ])
            }
            "/drep_metadata" => json!([
                {"drep_id": "drep1high", "meta_json": {"body": {"givenName": {"@value": "High"}}}},
                {"drep_id": "drep1low", "meta_json": {"body": {"givenName": "  "}}},
            ]),
            other => panic!("unexpected Koios request {other}"),
        })
        .await;
        let delegates = fetch_vote_delegates(vec![server.uri()]).await.unwrap();
        let listed: Vec<(&str, &str)> = delegates
            .iter()
            .map(|drep| (drep.identifier.as_str(), drep.display_name.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("drep_always_abstain", "Always Abstain"),
                ("drep_always_no_confidence", "Always No Confidence"),
                ("drep1high", "High"),
                ("drep1low", "DRep low"),
            ]
        );
        assert_eq!(
            delegates[2].total_stake_smallest_unit.as_deref(),
            Some("1000")
        );
    }

    #[tokio::test]
    async fn a_drep_not_asked_for_is_refused() {
        let server = koios(|path, _| match path {
            "/drep_list" => json!([{"drep_id": "drep1asked"}]),
            "/drep_info" => json!([{"drep_id": "drep1other", "active": true, "amount": "1"}]),
            other => panic!("unexpected Koios request {other}"),
        })
        .await;
        assert!(fetch_vote_delegates(vec![server.uri()]).await.is_err());
    }
}
