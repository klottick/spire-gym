//! spire-k79: long standalone Standard combats past the old 999-identity cap, through the public API only (rows, typed
//! causes, commit and freeze). Exact native identity censuses live in the spire-core k79 unit tests.
use serde_json::{json, Value};
use spire_core::combat::rng::Partition;
use spire_env::*;

fn catalog_bytes(entry: &Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"catalog_schema_id": STANDARD_COMBAT_CATALOG_SCHEMA_ID, "profile_id": STANDARD_COMBAT_PROFILE_ID, "entries": [entry]})).unwrap()
}
fn catalog(entry: &Value) -> CombatTrainingCatalog { CombatTrainingCatalog::standard_from_json(&catalog_bytes(entry)).unwrap() }
fn dense(entry: &Value) -> CombatTrainingSession { CombatTrainingSession::new_standard(catalog(entry), Partition::Test).unwrap() }
fn compact(entry: &Value, preset: StandardCombatCapacityPreset) -> CombatTrainingSession {
    CombatTrainingSession::new_standard_with_config(catalog(entry), Partition::Test, StandardCombatSessionConfig::compact(preset)).unwrap()
}
fn c(card: &str) -> Value { json!({"card": card, "upgrades": 0, "misc": 0}) }
fn g(card: &str) -> Value { json!({"card": card, "generated": true}) }
fn entry(id: &str, deck: Vec<Value>, relics: Vec<&str>) -> Value {
    json!({"id": id, "character": "ironclad", "ascension": 0, "encounter": "jaw_worm", "hp": 999, "max_hp": 999, "gold": 0,
        "deck": deck, "relics": relics, "potions": [null, null, null]})
}
fn field(group: &str, name: &str) -> usize {
    let d = standard_combat_observation_spec(&RunCapacities::standard_default()).unwrap().descriptor();
    let t = d["tensors"].as_array().unwrap().iter().find(|t| t["key"] == group).unwrap();
    t["fields"].as_array().unwrap().iter().position(|f| f == name).unwrap()
}
fn vocab(family: &str, name: &str) -> i64 {
    standard_vocab_manifest()["families"][family].as_array().unwrap().iter().position(|v| v == name).unwrap() as i64
}
fn verb_index(o: &RunObservation, verb: &str) -> usize {
    let g = o.group("actions").unwrap();
    let width = *g.shape.last().unwrap();
    o.action_mask.iter().enumerate().filter(|(_, m)| **m == 1).map(|(i, _)| i)
        .find(|i| g.values[i * width + field("actions", "verb")] == vocab("verb", verb)).unwrap_or_else(|| panic!("no legal {verb}"))
}
/// Published `combat_cards` rows.
fn rows(o: &RunObservation) -> usize {
    o.group("combat_cards").unwrap().occupied.as_ref().unwrap().iter().filter(|v| **v != 0).count()
}

/// Ironclad vs Jaw Worm with `strikes` Strikes plus Transmutation, Transmutation alone in hand at energy `energy`, and
/// `wounds` position-generated Wounds in the draw pile: `strikes + 1 + wounds` rows before the play, and the play adds
/// exactly `energy` colorless cards (X = energy, no Chemical X).
fn transmutation(id: &str, strikes: usize, wounds: usize, energy: i32) -> Value {
    let mut deck = vec![c("strike"); strikes];
    deck.push(c("transmutation"));
    let mut e = entry(id, deck, vec![]);
    let mut draw = vec![c("strike"); strikes];
    draw.extend(vec![g("wound"); wounds]);
    e["position"] = json!({"player": {"energy": energy}, "piles": {"hand": [c("transmutation")], "draw": draw}});
    e
}

fn overflow_is_committed_and_frozen(s: &mut CombatTrainingSession, b: &CombatPolicyBoundary, expected: RunSessionError, cause: RunSessionError) {
    let play = verb_index(&b.observation, "play_card");
    let error = s.step(b.token, RunActionIndex(play as i64)).unwrap_err();
    assert_eq!(error, expected);
    assert_eq!(s.fault_cause(), Some(cause));
    let diagnostic = s.diagnostic();
    assert_eq!(diagnostic["last_step_committed"], true, "{diagnostic}");
    assert_eq!(diagnostic["accepted_steps"], 1, "{diagnostic}");
    assert_eq!(s.step(b.token, RunActionIndex(play as i64)).unwrap_err(), expected, "the session is frozen");
}

#[test]
fn k79_dense_publishes_1000_identities() {
    let e = transmutation("dense-1000", 998, 0, 1);
    let mut s = dense(&e);
    let b = s.reset(Some(7), None).unwrap();
    assert_eq!(rows(&b.observation), 999);
    let r = s.step(b.token, RunActionIndex(verb_index(&b.observation, "play_card") as i64)).unwrap();
    assert!(!r.terminated);
    assert_eq!(rows(&r.boundary.observation), 1_000, "the 1,000th identity is a published row");
}

#[test]
fn k79_dense_overflow_is_typed_capacity_and_committed() {
    let e = transmutation("dense-1025", 998, 0, 26);
    let mut s = dense(&e);
    let b = s.reset(Some(7), None).unwrap();
    assert_eq!(rows(&b.observation), 999);
    let capacity = RunSessionError::Capacity { group: "combat_cards", required: 1_025, capacity: 1_024 };
    overflow_is_committed_and_frozen(&mut s, &b, capacity.clone(), capacity);
}

#[test]
fn k79_compact_bounds_overflow_is_delivery_fault_with_capacity_cause() {
    let e = transmutation("bounds-1025", 998, 0, 26);
    let mut s = compact(&e, StandardCombatCapacityPreset::Bounds);
    let b = s.reset(Some(7), None).unwrap();
    assert_eq!(rows(&b.observation), 999);
    overflow_is_committed_and_frozen(&mut s, &b, RunSessionError::DeliveryFault("post-step combat encoding failed"),
        RunSessionError::Capacity { group: "combat_cards", required: 1_025, capacity: 1_024 });
}

#[test]
fn k79_compact_play_overflow_is_delivery_fault_with_capacity_cause() {
    // 95 Strikes + Transmutation = 96 permanent rows (the Play preset's permanent capacity) + 736 Wounds = 832 rows.
    let e = transmutation("play-833", 95, 736, 1);
    let mut s = compact(&e, StandardCombatCapacityPreset::Play);
    let b = s.reset(Some(7), None).unwrap();
    assert_eq!(rows(&b.observation), 832);
    overflow_is_committed_and_frozen(&mut s, &b, RunSessionError::DeliveryFault("post-step combat encoding failed"),
        RunSessionError::Capacity { group: "combat_cards", required: 833, capacity: 832 });
}

#[test]
fn k79_supplied_entry_keeps_the_999_identity_admission() {
    let strikes = |n: usize| vec![c("strike"); n];
    let admitted = entry("mop-997", strikes(997), vec!["mark_of_pain"]);
    let mut s = dense(&admitted);
    let b = s.reset(Some(7), None).unwrap();
    assert_eq!(rows(&b.observation), 999, "997 permanent cards plus Mark of Pain's two Wounds");
    let rejected = entry("mop-998", strikes(998), vec!["mark_of_pain"]);
    let error = CombatTrainingCatalog::standard_from_json(&catalog_bytes(&rejected)).unwrap_err();
    assert_eq!(error, RunSessionError::Input(
        "Standard combat entry setup rejected (deck plus entry-generated cards above 999, or an inadmissible setup)"));
}

#[test]
fn k79_toolbox_first_pick_publishes_1000_rows() {
    let e = entry("toolbox-999", vec![c("strike"); 999], vec!["toolbox"]);
    for mut s in [dense(&e), compact(&e, StandardCombatCapacityPreset::Bounds)] {
        let b = s.reset(Some(7), None).unwrap();
        assert_eq!(rows(&b.observation), 999, "the published Toolbox offer issued no card");
        let r = s.step(b.token, RunActionIndex(verb_index(&b.observation, "choose_card_offer") as i64)).unwrap();
        assert!(!r.terminated);
        assert_eq!(rows(&r.boundary.observation), 1_000, "the pick is runtime work past the opening limit");
    }
}
