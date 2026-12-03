//! spire-k79: the issued-identity set, its O(1) allocator and the raised runtime issuance bound.
use super::super::*;
use super::super::model::{IssuedCards, OwnedCard, State, ISSUED_COMBAT_CARDS_LIMIT};
use super::super::{card_state, engine, piles};
use super::{full_runtime, support::base_scenario};
use crate::content::CardId;

/// The runtime issuance bound as a count.
pub(super) const LIMIT: usize = ISSUED_COMBAT_CARDS_LIMIT as usize;

fn h(n: u64) -> CardHandle { card_state::handle(CardInstanceId(n)) }

/// Issue fresh identities, each backed by a real owned (retired, inactive) card, until `total` are issued.
pub(super) fn fill_issued(state: &mut State, total: usize) {
    let mut next = state.card_ids_issued.next_numeric().unwrap();
    while state.card_ids_issued.len() < total {
        let card = card_state::generated(CardId::Anger, CardInstanceId(next), 0).unwrap();
        assert!(state.card_ids_issued.insert(card_state::handle(card.instance)));
        state.inactive_cards.push(OwnedCard::Full(card));
        next += 1;
    }
}

fn create(destination: CardDestination) -> Effect {
    Effect { source: Source::None, target: Some(Actor::Player),
        kind: EffectKind::CreateCard { id: CardId::Wound, destination, upgrades: 0 } }
}

#[test]
fn k79_numeric_max_tracks_every_mutation() {
    // Lexical order puts "1000" before "999"; the numeric maximum is 1000.
    let mut issued: IssuedCards = [h(999), h(1000)].into();
    assert_eq!(issued.next_numeric(), Ok(1001));
    assert!(!issued.insert(h(1000)), "a duplicate is not issued again");
    assert!(issued.insert(h(5)));
    assert_eq!(issued.next_numeric(), Ok(1001), "a smaller id leaves the maximum");
    assert!(issued.insert(h(70_000)));
    assert_eq!(issued.next_numeric(), Ok(70_001));
    assert_eq!(issued.next_numeric(), issued.next_numeric_by_scan());
    // Whole-set replacement at equal cardinality with a different maximum rebuilds the derived maximum.
    let len = issued.len() as u64;
    let replaced: IssuedCards = (1..=len).map(h).collect();
    assert_eq!(replaced.len(), issued.len());
    assert_eq!(replaced.next_numeric(), Ok(len + 1));
    issued = replaced;
    assert!(issued.remove(&h(len)), "test-only removal of the maximum rebuilds it");
    assert_eq!(issued.next_numeric(), Ok(len));
    assert_eq!(issued.next_numeric(), issued.next_numeric_by_scan());
    // Sparse ids, an empty set, a non-numeric legacy-style handle and u64::MAX keep the scan's typed results.
    let sparse: IssuedCards = [h(3), h(40), h(7)].into();
    assert_eq!(sparse.next_numeric(), Ok(41));
    assert_eq!(IssuedCards::default().next_numeric(), Ok(1));
    let mut odd = IssuedCards::default();
    assert!(odd.insert(CardHandle::parse("-3").unwrap()));
    assert!(matches!(odd.next_numeric(), Err(InputError::Invariant(_))));
    assert_eq!(odd.next_numeric(), odd.next_numeric_by_scan());
    let top: IssuedCards = [h(u64::MAX)].into();
    assert_eq!(top.next_numeric(), Err(InputError::Bound(EngineBound::new(
        "combat_card_identity", i128::from(u64::MAX), i128::from(u64::MAX) + 1))));
    assert_eq!(top.next_numeric(), top.next_numeric_by_scan());
    issued.clear();
    assert!(issued.is_empty());
    assert_eq!(issued.next_numeric(), Ok(1));
}

#[test]
fn k79_equality_and_debug_see_only_the_handle_set() {
    let mut built = IssuedCards::default();
    for n in [3, 1, 2] { built.insert(h(n)); }
    let collected: IssuedCards = [h(1), h(2), h(3)].into();
    assert_eq!(built, collected, "different histories, same handles");
    let mut limited = collected.clone();
    limited.set_issue_limit(999);
    assert_eq!(limited, collected, "the transient entry limit is not combat state");
    let bare: std::collections::BTreeSet<CardHandle> = [h(1), h(2), h(3)].into();
    assert_eq!(limited, bare);
    assert_eq!(bare, limited);
    assert_eq!(format!("{limited:?}"), format!("{bare:?}"), "Debug prints exactly the handle set");
}

#[test]
fn k79_failed_issuance_then_retry_allocates_the_same_id() {
    let mut combat = full_runtime::entered_combat(1, 1, |_| {});
    fill_issued(&mut combat.state, LIMIT);
    let before = combat.state.card_ids_issued.clone();
    assert_eq!(piles::next_generated_instance(&combat.state), Err(InputError::Bound(EngineBound::new(
        "issued_combat_cards", LIMIT as i128, LIMIT as i128 + 1))));
    assert_eq!(combat.state.card_ids_issued, before, "a refused issuance mutates nothing");
    // The inserting operation itself refuses at the bound and leaves the set, its next id and the piles unchanged.
    let expected = before.next_numeric_by_scan().unwrap();
    let card = card_state::generated(CardId::Wound, CardInstanceId(expected), 0).unwrap();
    let discard = combat.state.piles.discard.clone();
    assert_eq!(piles::insert_generated_with(&mut combat.state, card.clone(), CardDestination::Discard, piles::MasterRealityRoute::Creation),
        Err(EffectError::Invalid(InputError::Bound(EngineBound::new("issued_combat_cards", LIMIT as i128, LIMIT as i128 + 1)))));
    assert_eq!(combat.state.card_ids_issued, before);
    assert_eq!(combat.state.card_ids_issued.next_numeric(), Ok(expected), "a refused insertion does not advance the next id");
    assert_eq!(combat.state.piles.discard, discard);
    // Make room by retiring one non-maximal identity through whole-set replacement (equal maximum).
    let retired = combat.state.inactive_cards.remove(0);
    combat.state.card_ids_issued = before.iter().filter(|handle| **handle != retired.handle()).cloned().collect();
    assert_eq!(combat.state.card_ids_issued.next_numeric(), Ok(expected), "freeing room keeps the numeric maximum");
    assert_eq!(piles::next_generated_instance(&combat.state), Ok(CardInstanceId(expected)));
    let mut inserted = combat.state.clone();
    assert_eq!(piles::insert_generated_with(&mut inserted, card, CardDestination::Discard, piles::MasterRealityRoute::Creation), Ok(()));
    assert!(inserted.card_ids_issued.contains(&h(expected)));
    assert_eq!(inserted.card_ids_issued.next_numeric(), Ok(expected + 1));
    combat.state.pending.push_back(create(CardDestination::Discard));
    assert_ne!(engine::resolve(&mut combat.state).status, TransitionStatus::Fault);
    assert!(combat.state.card_ids_issued.contains(&h(expected)));
    assert_eq!(combat.state.card_ids_issued.len(), LIMIT);
}

#[test]
fn k79_clone_and_snapshot_compare_allocate_the_same_next_id_and_full_restore_is_rejected() {
    let mut combat = full_runtime::entered_combat(1, 1, |_| {});
    for _ in 0..3 { combat.state.pending.push_back(create(CardDestination::Discard)); }
    assert_ne!(engine::resolve(&mut combat.state).status, TransitionStatus::Fault);
    let next = piles::next_generated_instance(&combat.state).unwrap();
    // `Combat::restore` admits only legacy-compatible snapshots; full combats are copied by clone (the search-world path).
    assert!(Combat::restore(&combat.snapshot()).is_err());
    let copied = combat.clone();
    assert_eq!(piles::next_generated_instance(&copied.state), Ok(next));
    let world = combat.state.clone();
    assert_eq!(piles::next_generated_instance(&world), Ok(next));
    assert_eq!(copied.state, combat.state);
    assert!(snapshot::compare(&copied.snapshot(), &combat.snapshot()).is_none());
    // A rebuilt (not cloned) set with the same handles compares equal and allocates the same id.
    let mut rebuilt = combat.state.clone();
    rebuilt.card_ids_issued = combat.state.card_ids_issued.iter().rev().cloned().collect();
    assert_eq!(rebuilt, combat.state);
    assert_eq!(piles::next_generated_instance(&rebuilt), Ok(next));
    assert_eq!(format!("{:?}", combat.state.card_ids_issued), format!("{:?}", *combat.state.card_ids_issued));
}

#[test]
fn k79_legacy_restore_round_trip_keeps_the_issued_handles_and_next_id() {
    let mut scenario = base_scenario();
    scenario.piles.draw.push(CardInstance { instance_id: h(500), card_id: CardKind::Strike, upgraded: false });
    let legacy = Combat::new(&scenario).unwrap();
    let restored = Combat::restore(&legacy.snapshot()).unwrap();
    assert_eq!(restored.state.card_ids_issued, legacy.state.card_ids_issued);
    assert!(restored.state.card_ids_issued.contains(&h(500)));
    assert_eq!(restored.state.card_ids_issued.next_numeric(), Ok(501), "the restored set parses the same numeric maximum");
    assert_eq!(restored.state.card_ids_issued.next_numeric(), legacy.state.card_ids_issued.next_numeric());
    assert_eq!(restored.state.card_ids_issued.next_numeric(), restored.state.card_ids_issued.next_numeric_by_scan());
    assert!(snapshot::compare(&restored.snapshot(), &legacy.snapshot()).is_none());
}

#[test]
fn k79_generation_past_999_identities_succeeds() {
    let mut combat = full_runtime::entered_combat(1, 1, |_| {});
    fill_issued(&mut combat.state, 999);
    assert!(engine::validate_runtime(&combat.state).is_ok());
    let expected = combat.state.card_ids_issued.next_numeric_by_scan().unwrap();
    combat.state.pending.push_back(create(CardDestination::Discard));
    assert_ne!(engine::resolve(&mut combat.state).status, TransitionStatus::Fault, "{:?}", combat.state.fault);
    assert_eq!(combat.state.card_ids_issued.len(), 1_000);
    assert!(combat.state.piles.discard.iter().any(|card| card.handle() == h(expected)), "the new id is max + 1");
    assert!(engine::validate_runtime(&combat.state).is_ok(), "1,000 owned cards are a valid full-runtime combat");
}

#[test]
fn k79_issued_bound_is_32767() {
    assert_eq!(ISSUED_COMBAT_CARDS_LIMIT, 32_767);
    let mut combat = full_runtime::entered_combat(1, 1, |_| {});
    fill_issued(&mut combat.state, LIMIT - 1);
    assert!(engine::validate_runtime(&combat.state).is_ok());
    let first = create(CardDestination::Discard);
    let second = create(CardDestination::Hand);
    combat.state.pending.push_back(first);
    combat.state.pending.push_back(second.clone());
    let discard_before = combat.state.piles.discard.len();
    let hand_before = combat.state.piles.hand.clone();
    assert_eq!(engine::resolve(&mut combat.state).status, TransitionStatus::Fault);
    assert_eq!(combat.state.fault.as_ref().unwrap().kind, FaultKind::Bound(EngineBound::new(
        "issued_combat_cards", 32_767, 32_768)));
    assert_eq!(combat.state.current, Some(second), "the refused creation is retained as current work");
    assert_eq!(combat.state.piles.discard.len(), discard_before + 1, "the first creation succeeded");
    assert_eq!(combat.state.piles.hand, hand_before, "the refused creation inserted nothing");
    assert_eq!(combat.state.card_ids_issued.len(), LIMIT);
    assert!(engine::validate_runtime(&combat.state).is_ok());
}

#[test]
fn k79_legacy_runtime_and_scenario_stay_999() {
    let mut scenario = base_scenario();
    scenario.piles.draw = (4..=1_000).map(|id| CardInstance { instance_id: h(id), card_id: CardKind::Strike, upgraded: false })
        .collect();
    assert!(Combat::new(&scenario).is_err(), "a legacy scenario keeps the 1..=999 card bound");
    scenario.piles.draw.pop();
    let mut legacy = Combat::new(&scenario).unwrap();
    assert!(engine::validate_runtime(&legacy.state).is_ok());
    let extra = CardInstance { instance_id: h(1_000), card_id: CardKind::Strike, upgraded: false };
    legacy.state.piles.draw.push(OwnedCard::Legacy(extra));
    legacy.state.card_ids_issued.insert(h(1_000));
    assert!(engine::validate_runtime(&legacy.state).is_err(), "legacy runtime ownership keeps the 999 bound");
}

#[test]
fn k79_allocation_does_not_rescan() {
    let mut combat = full_runtime::entered_combat(1, 1, |_| {});
    let rebuilds = IssuedCards::rebuilds();
    let started = std::time::Instant::now();
    let mut marks = vec![];
    for allocation in 1..=30_000_usize {
        let instance = piles::next_generated_instance(&combat.state).unwrap();
        if combat.state.card_ids_issued.len() <= 4_096 {
            assert_eq!(Ok(instance.0), combat.state.card_ids_issued.next_numeric_by_scan(), "oracle at {allocation}");
        }
        let card = card_state::generated(CardId::Wound, instance, 0).unwrap();
        piles::insert_generated(&mut combat.state, card, CardDestination::Discard).unwrap();
        if [1_000, 10_000, 30_000].contains(&allocation) { marks.push((allocation, started.elapsed())); }
    }
    assert_eq!(IssuedCards::rebuilds(), rebuilds, "no allocation rebuilds the issued set");
    let scan_started = std::time::Instant::now();
    let _ = combat.state.card_ids_issued.next_numeric_by_scan();
    eprintln!("k79 allocation timings (cumulative): {marks:?}; one O(n) scan at n={}: {:?}",
        combat.state.card_ids_issued.len(), scan_started.elapsed());
}
