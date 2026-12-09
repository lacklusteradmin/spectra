use super::*;

/// Every transfer's runestone is the bytes ord's encoding writes, which the
/// same library reads back as that edict and pointer.
#[test]
fn a_transfer_runestone_is_the_one_ords_encoding_writes() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/runestones.json")).unwrap();
    let transfers = fixture["transfers"].as_array().unwrap();
    assert!(transfers.len() >= 6);
    for case in transfers {
        let id = RuneId::parse(case["id"].as_str().unwrap()).unwrap();
        assert_eq!(id.to_string(), case["id"]);
        let script = transfer_runestone(
            id,
            case["amount"].as_str().unwrap().parse().unwrap(),
            case["output"].as_u64().unwrap() as u32,
            case["pointer"].as_u64().unwrap() as u32,
        );
        assert_eq!(hex::encode(script), case["script"], "{case}");
    }
}

#[test]
fn a_rune_id_is_two_canonical_decimals_past_the_genesis_block() {
    for valid in [
        "1:0",
        "840000:3",
        "18446744073709551615:4294967295",
        " 840000:3 ",
    ] {
        assert!(RuneId::parse(valid).is_some(), "{valid}");
    }
    for invalid in [
        "0:0",
        "0:1",
        "840000",
        "840000:",
        ":3",
        "840000:03",
        "0840000:3",
        "840000:3:1",
        "840000:-3",
        "840000:4294967296",
        "18446744073709551616:0",
        "UNCOMMON•GOODS",
    ] {
        assert!(RuneId::parse(invalid).is_none(), "{invalid}");
    }
}
