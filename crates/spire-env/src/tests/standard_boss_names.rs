//! Standard creation boss names (spire-dww): the public creation vocabulary ("BronzeAutomaton") must reach the core's
//! seen-boss history under the core's own name, so a seen Bronze Automaton is excluded from unseen-first selection.
use super::standard_traversal::{context, drive, simple_action, standard_session, CHARACTERS};
use crate::{StandardCreation, StandardNeow};
use spire_core::{
    content::{CardId, EncounterId},
    run::CreationProfile,
};

const ACT2: [EncounterId; 3] = [EncounterId::Champ, EncounterId::BronzeAutomaton, EncounterId::Collector];

/// Drives a supplied Standard run until Act 2 begins and returns the Act 2 boss on its map.
fn act2_boss(character: spire_core::content::Character, ascension: u8, seed: u8, creation: StandardCreation) -> EncounterId {
    let (mut session, _) = standard_session(character, ascension, seed, creation);
    drive(&mut session, 6_000, |obs| context(obs).0 >= 2, simple_action)
        .unwrap_or_else(|failure| panic!("{character:?} A{ascension} seed {seed:#x}: {} at {}", failure.error, failure.checkpoint));
    let run = session.run_for_test().expect("live run at Act 2");
    run.public_map().and_then(|map| map.boss).unwrap_or_else(|| panic!("{character:?} A{ascension} seed {seed:#x}: no Act 2 boss icon"))
}

#[test]
fn experienced_creation_uses_core_boss_names() {
    // The default creation seeds the same seen sets as the core's experienced profile (order is not semantic).
    let sorted = |mut acts: [Vec<&'static str>; 3]| { for act in &mut acts { act.sort_unstable(); } acts };
    assert_eq!(sorted(StandardCreation::experienced().profile().seen_bosses), sorted(CreationProfile::experienced().seen_bosses));
    // Every partial seen set uses Standard's encounter-to-history mapping (simulator history names), in the public target order.
    const CORE: [[&str; 3]; 3] = [["Guardian", "Hexaghost", "SlimeBoss"], ["Champ", "Automaton", "Collector"], ["AwakenedOne", "TimeEater", "DonuAndDeca"]];
    for act in 0..3 {
        for mask in 0u8..8 {
            let mut creation = StandardCreation { neow: StandardNeow::Short, seen_bosses: [[false; 3]; 3], stored_note: (CardId::IronWave, 0) };
            for i in 0..3 { creation.seen_bosses[act][i] = mask & (1 << i) != 0; }
            let expected = (0..3).filter(|i| mask & (1 << i) != 0).map(|i| CORE[act][i]).collect::<Vec<_>>();
            assert_eq!(creation.profile().seen_bosses[act], expected, "act {} mask {mask:#05b}", act + 1);
            // The public JSON keeps the public vocabulary ("BronzeAutomaton") and round-trips.
            let json = creation.to_json();
            assert_eq!(StandardCreation::from_json(&json).unwrap(), creation);
            if act == 1 && mask & 0b010 != 0 { assert!(json["seen_bosses"][1].as_array().unwrap().iter().any(|n| n == "BronzeAutomaton")); }
        }
    }
}

#[test]
fn experienced_act2_boss_draws_every_act2_boss() {
    let mut seen = Vec::new();
    for (c, character) in CHARACTERS.into_iter().enumerate() {
        for ascension in [0, 20] {
            for s in 0..3u8 {
                let seed = 0xD0 + 8 * s + 2 * c as u8 + u8::from(ascension == 20);
                let boss = act2_boss(character, ascension, seed, StandardCreation::experienced());
                assert!(ACT2.contains(&boss), "{character:?} A{ascension}: {boss:?}");
                seen.push(boss);
            }
        }
    }
    let counts = ACT2.map(|boss| seen.iter().filter(|b| **b == boss).count());
    eprintln!("experienced Act 2 bosses (Champ, BronzeAutomaton, Collector): {counts:?}");
    assert!(counts.iter().all(|n| *n > 0), "every Act 2 boss is drawn for experienced runs: {counts:?}");
}

#[test]
fn partially_seen_act2_selects_the_first_unseen_boss() {
    // (seen Champ, BronzeAutomaton, Collector) -> the first unseen boss in Champ, Automaton, Collector order.
    let cases = [([true, true, false], EncounterId::Collector), ([true, false, true], EncounterId::BronzeAutomaton),
        ([false, true, true], EncounterId::Champ), ([false, true, false], EncounterId::Champ)];
    for (c, character) in CHARACTERS.into_iter().enumerate() {
        for (k, (seen, expected)) in cases.into_iter().enumerate() {
            let mut creation = StandardCreation::experienced();
            creation.seen_bosses[1] = seen;
            let seed = 0x40 + 4 * k as u8 + c as u8;
            assert_eq!(act2_boss(character, 0, seed, creation), expected, "{character:?} seen {seen:?}");
        }
    }
}
