//! A native script's time bounds read branch by branch, against an
//! evaluation of its JSON written here from cardano-ledger's
//! `evalTimelock`: a spend valid from `start` (inclusive) until `ttl`
//! (exclusive) meets `after s` when it has a start of at least `s`, and
//! `before s` when it has an end of at most `s`.

use super::*;
use serde_json::{Value, json};

fn key(name: char) -> String {
    name.to_string().repeat(56)
}

fn sig(name: char) -> Value {
    json!({"type": "sig", "keyHash": key(name)})
}

fn after(slot: u64) -> Value {
    json!({"type": "after", "slot": slot})
}

fn before(slot: u64) -> Value {
    json!({"type": "before", "slot": slot})
}

fn all(scripts: Vec<Value>) -> Value {
    json!({"type": "all", "scripts": scripts})
}

fn any(scripts: Vec<Value>) -> Value {
    json!({"type": "any", "scripts": scripts})
}

fn at_least(required: u64, scripts: Vec<Value>) -> Value {
    json!({"type": "atLeast", "required": required, "scripts": scripts})
}

fn parse(script: &Value) -> NativeScript {
    NativeScript::parse(&script.to_string()).unwrap()
}

/// Whether `script` holds for a spend `signed` by those keys and valid from
/// `start` until `ttl`, an end open when unset.
fn evaluate(script: &Value, signed: &[String], start: Option<u64>, ttl: Option<u64>) -> bool {
    let holding = || {
        script["scripts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|inner| evaluate(inner, signed, start, ttl))
            .count()
    };
    let slot = || script["slot"].as_u64().unwrap();
    match script["type"].as_str().unwrap() {
        "sig" => signed
            .iter()
            .any(|key| Some(key.as_str()) == script["keyHash"].as_str()),
        "after" => start.is_some_and(|start| slot() <= start),
        "before" => ttl.is_some_and(|ttl| ttl <= slot()),
        "all" => holding() == script["scripts"].as_array().unwrap().len(),
        "any" => holding() >= 1,
        "atLeast" => holding() as u64 >= script["required"].as_u64().unwrap(),
        other => panic!("{other}"),
    }
}

/// Every set of the keys `script` names.
fn key_sets(script: &Value) -> Vec<Vec<String>> {
    fn named(script: &Value, keys: &mut Vec<String>) {
        if let Some(key) = script["keyHash"].as_str() {
            keys.push(key.to_string());
        }
        for inner in script["scripts"].as_array().into_iter().flatten() {
            named(inner, keys);
        }
    }
    let mut keys = Vec::new();
    named(script, &mut keys);
    (0..1usize << keys.len())
        .map(|mask| {
            (0..keys.len())
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| keys[i].clone())
                .collect()
        })
        .collect()
}

fn hashes(keys: &[String]) -> Vec<[u8; 28]> {
    keys.iter()
        .map(|key| hex::decode(key).unwrap().try_into().unwrap())
        .collect()
}

/// Checks `script` in every slot to `horizon`, which lies past every bound
/// it names, so that whether it can be spent no longer changes there. Each
/// key is named once, so the fewest signatures that satisfy it is the
/// smallest set of keys that does.
fn check(script: &Value, horizon: u64) {
    let parsed = parse(script);
    let sets = key_sets(script);
    let every_key = sets.last().unwrap().clone();
    // A spend valid in `slot` can satisfy the script exactly when one valid
    // from `slot` until the next does with every key: no spend valid in
    // `slot` meets more bounds.
    let open = |slot: u64| evaluate(script, &every_key, Some(slot), Some(slot + 1));
    for now in 0..=horizon {
        for lifetime in [1, 7, 7_200] {
            let Some((start, ttl)) = parsed.spend_validity(now, now + lifetime) else {
                assert!(!open(now), "{script} in {now}");
                continue;
            };
            let context = format!("{script} in {now}: {start:?}..{ttl}");
            assert!(
                start.is_none_or(|start| start <= now) && now < ttl && ttl <= now + lifetime,
                "{context}"
            );
            for signed in &sets {
                let holds = evaluate(script, signed, start, Some(ttl));
                if evaluate(script, signed, Some(now), Some(now + 1)) {
                    assert!(holds, "{context} refuses {signed:?}");
                }
                assert_eq!(
                    parsed.satisfied(&hashes(signed), start, ttl),
                    holds,
                    "{context} {signed:?}"
                );
            }
            let fewest = sets
                .iter()
                .filter(|signed| evaluate(script, signed, start, Some(ttl)))
                .map(|signed| signed.len() as u64)
                .min();
            assert!(fewest.is_some(), "{context}");
            assert_eq!(parsed.fewest_signers(start, ttl), fewest, "{context}");
        }
        assert_eq!(
            parsed.spendable_from(now),
            (now..=horizon).find(|slot| open(*slot)),
            "{script} from {now}"
        );
    }
    let open_slots: Vec<u64> = (0..=horizon).filter(|slot| open(*slot)).collect();
    let validity = match (open_slots.first(), open_slots.last()) {
        (Some(&first), Some(&last)) => (
            (first > 0).then_some(first),
            (last < horizon).then_some(last + 1),
        ),
        _ => (None, Some(0)),
    };
    assert_eq!(parsed.validity(), validity, "{script}");
}

/// In every slot, a spend's validity meets the bounds of each branch that
/// can be satisfied then and no other: any set of signatures a spend valid
/// then could be satisfied by satisfies it, and its threshold is the fewest
/// that do.
#[test]
fn a_spend_meets_the_bounds_of_every_branch_it_can_satisfy() {
    for script in [
        any(vec![all(vec![sig('a'), before(100)]), sig('b')]),
        at_least(2, vec![sig('a'), sig('b'), after(50)]),
        all(vec![
            sig('c'),
            any(vec![
                all(vec![sig('a'), before(100)]),
                all(vec![sig('b'), after(50)]),
            ]),
        ]),
        any(vec![
            all(vec![sig('a'), before(100)]),
            all(vec![sig('b'), before(200)]),
        ]),
        any(vec![
            all(vec![sig('a'), before(100)]),
            all(vec![sig('b'), after(200)]),
        ]),
        at_least(
            2,
            vec![
                all(vec![sig('a'), after(20), before(120)]),
                any(vec![sig('b'), before(60)]),
                all(vec![sig('c'), after(80)]),
            ],
        ),
        all(vec![sig('a'), after(100), before(50)]),
        sig('a'),
    ] {
        check(&script, 300);
    }
}

/// `any[all[sig A, before 100], sig B]`: past slot 100, B still spends.
#[test]
fn an_expired_branch_beside_an_open_one_leaves_the_account_spendable() {
    let script = parse(&any(vec![all(vec![sig('a'), before(100)]), sig('b')]));
    assert_eq!(script.validity(), (None, None));
    let [a, b] = [hashes(&[key('a')]), hashes(&[key('b')])];
    // Before 100 either key spends, until 100.
    assert_eq!(script.spend_validity(50, 7_250), Some((None, 100)));
    assert!(script.satisfied(&a, None, 100) && script.satisfied(&b, None, 100));
    // From 100 on, B alone, for as long as asked.
    assert_eq!(script.spend_validity(150, 7_350), Some((None, 7_350)));
    assert_eq!(script.fewest_signers(None, 7_350), Some(1));
    assert!(script.satisfied(&b, None, 7_350) && !script.satisfied(&a, None, 7_350));
}

/// `atLeast 2 of [sig A, sig B, after 50]`: before slot 50 both keys spend.
#[test]
fn a_start_not_yet_reached_asks_for_more_signatures_instead() {
    let script = parse(&at_least(2, vec![sig('a'), sig('b'), after(50)]));
    assert_eq!(script.validity(), (None, None));
    assert_eq!(script.spend_validity(10, 7_210), Some((None, 7_210)));
    assert_eq!(script.fewest_signers(None, 7_210), Some(2));
    assert_eq!(script.spend_validity(60, 7_260), Some((Some(50), 7_260)));
    assert_eq!(script.fewest_signers(Some(50), 7_260), Some(1));
}

/// `all[sig C, any[all[sig A, before 100], all[sig B, after 50]]]`: each
/// inner branch keeps its own bound.
#[test]
fn a_branch_inside_another_keeps_its_own_bounds() {
    let script = parse(&all(vec![
        sig('c'),
        any(vec![
            all(vec![sig('a'), before(100)]),
            all(vec![sig('b'), after(50)]),
        ]),
    ]));
    assert_eq!(script.validity(), (None, None));
    assert_eq!(script.spend_validity(10, 7_210), Some((None, 100)));
    assert_eq!(script.spend_validity(70, 7_270), Some((Some(50), 100)));
    assert_eq!(script.spend_validity(150, 7_350), Some((Some(50), 7_350)));
}

/// Once its last branch expires, a script is locked for good, and says so
/// with that branch's slot.
#[test]
fn a_script_whose_every_branch_has_expired_is_locked_for_good() {
    let script = parse(&any(vec![
        all(vec![sig('a'), before(100)]),
        all(vec![sig('b'), before(200)]),
    ]));
    assert_eq!(script.validity(), (None, Some(200)));
    assert_eq!(script.spend_validity(150, 7_350), Some((None, 200)));
    assert_eq!(script.spend_validity(250, 7_450), None);
    assert_eq!(script.spendable_from(250), None);
    // Nor can a script whose bounds contradict each other be spent at all.
    let never = parse(&all(vec![sig('a'), after(100), before(50)]));
    assert_eq!(never.validity(), (None, Some(0)));
    assert_eq!(never.spendable_from(0), None);
}

/// A script that cannot be spent yet names the first slot it can be.
#[test]
fn a_script_not_yet_spendable_names_its_first_slot() {
    let gap = parse(&any(vec![
        all(vec![sig('a'), before(100)]),
        all(vec![sig('b'), after(200)]),
    ]));
    assert_eq!(gap.validity(), (None, None));
    assert_eq!(gap.spend_validity(150, 7_350), None);
    assert_eq!(gap.spendable_from(150), Some(200));
    let later = parse(&all(vec![sig('a'), after(50)]));
    assert_eq!(later.validity(), (Some(50), None));
    assert_eq!(later.spendable_from(10), Some(50));
}
