//! spire-k79: the standalone Standard opening keeps its 999 issuance limit (deck plus opening generation through the
//! first published decision) and its typed retained fault; every later step and every authored Run entry uses the
//! raised runtime limit.
use super::super::position::Position;
use super::super::*;
use super::k79_issued_identities::LIMIT;
use crate::content::{CardId, Character, EncounterId, RelicId};
use crate::run::{AuthoredRunStart, CardInstance, Run, RunError, RunFaultKind, RunRng, StandardCombatStart, StandardStartError};

fn start(cards: usize, relics: Vec<RelicId>, position: Option<Position>) -> StandardCombatStart {
    let deck = (1..=cards as u64).map(|instance| CardInstance { id: CardId::Strike, instance, upgrades: 0, misc: 0 }).collect();
    StandardCombatStart { character: Character::Ironclad, ascension: 0, encounter: EncounterId::JawWorm, burning: None,
        bottled_cards: vec![], position,
        resources: AuthoredRunStart { hp: 70, max_hp: 80, gold: 50, deck, relics, potions: vec![None; 3], relic_counters: Default::default() } }
}
fn prepared(start: StandardCombatStart) -> Run {
    Run::prepare_standard_combat(start, RunRng::new([7; 32], rng::Partition::Test, 0)).unwrap()
}
fn state(run: &Run) -> &model::State { &run.state().combat.as_ref().unwrap().state }

#[test]
fn k79_standalone_997_plus_mark_of_pain_enters_with_999_issued() {
    let mut run = prepared(start(997, vec![RelicId::MarkOfPain], None));
    run.enter_standard_combat_position().unwrap();
    let s = state(&run);
    assert_eq!(s.card_ids_issued.len(), 999, "997 permanent cards plus Mark of Pain's two Wounds");
    assert_eq!(s.card_ids_issued.issue_limit() as usize, LIMIT, "the opening limit ends at the first published decision");
    assert!(engine::validate_runtime(s).is_ok());
    assert_eq!(piles::next_generated_instance(s), Ok(CardInstanceId(1_000)), "the 1,000th identity is runtime work");
}

#[test]
fn k79_standalone_998_plus_mark_of_pain_keeps_the_original_opening_fault() {
    for position in [None, Some(Position { energy: Some(3), ..Position::default() })] {
        let with_position = position.is_some();
        let mut run = prepared(start(998, vec![RelicId::MarkOfPain], position));
        let Err(StandardStartError::Run(RunError::Faulted(first))) = run.enter_standard_combat_position() else {
            panic!("the standalone opening keeps its retained fault (position {with_position})")
        };
        let RunFaultKind::Combat(native) = &first.kind else { panic!("retained combat fault") };
        assert_eq!(native.record.kind, FaultKind::Bound(EngineBound::new("issued_combat_cards", 999, 1_000)));
        assert!(matches!(native.current.as_ref().map(|effect| &effect.kind), Some(EffectKind::CreateCard {
            id: CardId::Wound, destination: CardDestination::ShuffledDraw, upgrades: 0 })), "Mark of Pain's second Wound");
        assert_eq!(state(&run).card_ids_issued.len(), 999);
        assert_eq!(run.state().fault.as_ref(), Some(&first));
        // Run actions return the stored first fault; a second entry keeps the one-entry rejection.
        assert_eq!(run.choose_combat(CombatAction::EndTurn), Err(RunError::Faulted(first.clone())));
        assert_eq!(run.step(&crate::run::GameAction::Combat(CombatAction::EndTurn)), Err(RunError::Faulted(first.clone())));
        assert_eq!(run.enter_standard_combat_position().err(), Some(StandardStartError::Run(RunError::InvalidAction)));
        assert_eq!(run.state().fault.as_ref(), Some(&first), "the first fault is never replaced");
    }
}

#[test]
fn k79_toolbox_first_pick_is_runtime_work() {
    let mut run = prepared(start(999, vec![RelicId::Toolbox], None));
    run.enter_standard_combat_position().unwrap();
    let s = state(&run);
    assert_eq!(s.card_ids_issued.len(), 999, "publishing the Toolbox offer issues no card");
    assert_eq!(s.card_ids_issued.issue_limit() as usize, LIMIT);
    let offer = run.decision().unwrap().combat.unwrap().card_offer.expect("Toolbox's opening offer is the first published decision");
    run.choose_combat(CombatAction::ChooseCardOffer { index: 0 }).unwrap();
    let s = state(&run);
    assert!(run.state().fault.is_none());
    assert_eq!(s.card_ids_issued.len(), 1_000, "the pick issues the 1,000th identity");
    let view = run.state().combat.as_ref().unwrap().public_full().unwrap();
    assert!(view.hand.iter().any(|card| card.id == offer.cards[0]), "the picked card is in hand");
    assert_eq!(view.hand.len(), 6, "the queued opening draw completed in the same step");
}

fn card(id: CardId, generated: bool) -> super::super::position::PositionCard {
    super::super::position::PositionCard { id, upgrades: 0, misc: 0, generated }
}
/// Every owned card of a full-runtime combat (all custody zones), as `validate_runtime` counts them.
fn owned(s: &model::State) -> usize {
    s.piles.all(s.in_play.as_ref()).count() + s.stasis.len() + s.played_powers.len() + s.inactive_cards.len() + s.queued_autoplay.len()
}
fn census(run: &Run) -> (usize, usize, usize) {
    let s = state(run);
    assert!(engine::validate_runtime(s).is_ok());
    (s.card_ids_issued.len(), owned(s), s.inactive_cards.len())
}

/// The native census behind the env capacity fixtures (`spire-env/tests/k79_long_combat.rs`): Transmutation alone in hand
/// at energy E adds exactly E identities, all owned and none retired.
#[test]
fn k79_capacity_fixture_native_census() {
    for (strikes, wounds, energy, before, after) in [(998, 0, 1, 999, 1_000), (998, 0, 26, 999, 1_025), (95, 736, 1, 832, 833)] {
        let mut deck: Vec<CardInstance> = (1..=strikes as u64).map(|instance| CardInstance { id: CardId::Strike, instance, upgrades: 0, misc: 0 }).collect();
        deck.push(CardInstance { id: CardId::Transmutation, instance: strikes as u64 + 1, upgrades: 0, misc: 0 });
        let mut draw = vec![card(CardId::Strike, false); strikes];
        draw.extend(vec![card(CardId::Wound, true); wounds]);
        let position = Position { energy: Some(energy),
            piles: Some(super::super::position::PositionPiles { hand: vec![card(CardId::Transmutation, false)], draw_top: vec![], draw, discard: vec![], exhaust: vec![] }),
            ..Position::default() };
        let mut s = start(0, vec![], Some(position));
        s.resources.deck = deck;
        let mut run = prepared(s);
        run.enter_standard_combat_position().unwrap();
        assert_eq!(census(&run), (before, before, 0), "{strikes}+{wounds} at E={energy}");
        run.choose_combat(CombatAction::PlayCard { instance: strikes as u64 + 1, target: None }).unwrap();
        assert_eq!(census(&run), (after, after, 0), "{strikes}+{wounds} at E={energy}");
    }
}

/// The native census behind `k79_create_card_paths_continue_past_999_identities` (spire-env standard_3xq_findings).
#[test]
fn k79_create_card_paths_native_census() {
    let mut heart = start(995, vec![], None);
    heart.encounter = EncounterId::CorruptHeart;
    let mut run = prepared(heart);
    run.enter_standard_combat_position().unwrap();
    assert_eq!(census(&run), (995, 995, 0));
    run.choose_combat(CombatAction::EndTurn).unwrap();
    assert_eq!(census(&run), (1_000, 1_000, 0), "the Heart's five status cards");
    let mut chrysalis = start(997, vec![], None);
    chrysalis.resources.deck.iter_mut().for_each(|card| card.id = CardId::Chrysalis);
    let mut run = prepared(chrysalis);
    run.enter_standard_combat_position().unwrap();
    let play = state(&run).piles.hand[0].full().unwrap().instance.0;
    run.choose_combat(CombatAction::PlayCard { instance: play, target: None }).unwrap();
    assert_eq!(census(&run), (1_000, 1_000, 0), "Chrysalis's three skills");
}

/// The native census behind the purge probe of `k79_search_heap_past_999_identities` (spire-env m34s_search): five Double
/// Tap + Strike pairs past 999 identities retire each copy as an inactive owned card.
#[test]
fn k79_purge_fixture_native_census() {
    let mut deck: Vec<CardInstance> = (1..=994).map(|instance| CardInstance { id: CardId::Strike, instance, upgrades: 0, misc: 0 }).collect();
    deck.extend((995..=999).map(|instance| CardInstance { id: CardId::DoubleTap, instance, upgrades: 0, misc: 0 }));
    let mut hand = vec![card(CardId::DoubleTap, false); 5];
    hand.extend(vec![card(CardId::Strike, false); 5]);
    let position = Position { energy: Some(999),
        piles: Some(super::super::position::PositionPiles { hand, draw_top: vec![], draw: vec![card(CardId::Strike, false); 989], discard: vec![], exhaust: vec![] }),
        ..Position::default() };
    let mut s = start(0, vec![], Some(position));
    s.encounter = EncounterId::CorruptHeart;
    s.resources.deck = deck;
    let mut run = prepared(s);
    run.enter_standard_combat_position().unwrap();
    assert_eq!(census(&run), (999, 999, 0));
    let in_hand = |run: &Run, id: CardId| state(run).piles.hand.iter().map(|c| c.full().unwrap())
        .find(|c| c.id == id).map(|c| c.instance.0).unwrap_or_else(|| panic!("no {id:?} in hand"));
    for pair in 1..=5 {
        let tap = in_hand(&run, CardId::DoubleTap);
        run.choose_combat(CombatAction::PlayCard { instance: tap, target: None }).unwrap();
        let strike = in_hand(&run, CardId::Strike);
        run.choose_combat(CombatAction::PlayCard { instance: strike, target: Some(TargetId(1)) }).unwrap();
        assert_eq!(census(&run), (999 + pair, 999 + pair, pair), "pair {pair}: the Strike copy is retired, still owned");
    }
    assert_eq!(census(&run), (1_004, 1_004, 5));
}
