use crate::{
    combat::rng::Partition,
    content::{Character, EncounterId},
    run::{
        rooms, CreationProfile, GameAction, NeowReward, RoomScenario, RoomViewKind, Run,
        RunConfig, RunRng,
    },
};

const ALL_CHARACTERS: [Character; 4] = [
    Character::Ironclad,
    Character::Silent,
    Character::Defect,
    Character::Watcher,
];

fn seed_root(seed: u64) -> [u8; 32] {
    let mut root = [0u8; 32];
    root[..8].copy_from_slice(&seed.to_le_bytes());
    root
}

fn standard_run(character: Character, ascension: u8, full_neow: bool, seed: u64) -> Run {
    let profile = CreationProfile {
        neow_eligible: full_neow,
        ..CreationProfile::experienced()
    };
    Run::new_room_scenario(
        RunConfig { character, ascension },
        profile,
        RunRng::new(seed_root(seed), Partition::Test, 0),
        RoomScenario::Standard,
    )
    .unwrap()
}

/// Reconstructs the pre-i9n build order in-test: `map: None` and untouched map/boss RNG scopes
/// until `standard::neow::finish` runs `start_act` after Neow completes.
fn pre_i9n_standard_run(character: Character, ascension: u8, full_neow: bool, seed: u64) -> Run {
    let profile = CreationProfile {
        neow_eligible: full_neow,
        ..CreationProfile::experienced()
    };
    let mut run = standard_run(character, ascension, full_neow, seed);
    let baseline = Run::new(
        RunConfig { character, ascension },
        profile,
        RunRng::new(seed_root(seed), Partition::Test, 0),
    )
    .unwrap();
    // Reset map to None and restore the post-`Run::new` RNG (no map/boss draws yet).
    run.state_mut_for_test().map = None;
    run.state_mut_for_test().rng = baseline.state().rng.clone();
    assert!(run.public_map().is_none());
    run
}

fn is_act1_boss(boss: Option<EncounterId>) -> bool {
    matches!(
        boss,
        Some(EncounterId::Guardian | EncounterId::Hexaghost | EncounterId::SlimeBoss)
    )
}

#[test]
fn i9n_standard_publishes_act1_map_and_boss_at_neow() {
    for character in ALL_CHARACTERS {
        for ascension in [0u8, 20] {
            for full_neow in [true, false] {
                let run = standard_run(character, ascension, full_neow, 101 + u64::from(ascension));
                let decision = run.decision().unwrap();
                assert_eq!((decision.act, decision.floor), (1, 0));
                assert_eq!(decision.room.as_ref().unwrap().kind, RoomViewKind::Neow);
                let map = run
                    .public_map()
                    .expect("Standard Run must publish Act 1 map at Neow");
                assert_eq!(map.act, 1);
                assert!(is_act1_boss(map.boss), "unexpected Act 1 boss: {:?}", map.boss);
                assert!(map.current.is_none(), "no map node visited at Neow");
                assert_eq!(map.winged_moves, 0);
                assert!(!map.nodes.is_empty());
                assert!(map.nodes.iter().any(|n| !n.edges.is_empty()));
                assert!(map.nodes.iter().all(|n| !n.visited));
                assert!(
                    map.nodes.iter().any(|n| n.burning == Some(true)),
                    "public Act 1 map has a burning elite"
                );
            }
        }
    }
}

#[test]
fn i9n_standard_unseen_boss_priority_reflected_at_neow() {
    for (seen, expected) in [
        (vec!["Hexaghost", "SlimeBoss"], EncounterId::Guardian),
        (vec!["Guardian", "SlimeBoss"], EncounterId::Hexaghost),
        (vec!["Guardian", "Hexaghost"], EncounterId::SlimeBoss),
    ] {
        let mut profile = CreationProfile::experienced();
        profile.seen_bosses[0] = seen;
        let run = Run::new_room_scenario(
            RunConfig { character: Character::Ironclad, ascension: 0 },
            profile,
            RunRng::new(seed_root(42), Partition::Test, 0),
            RoomScenario::Standard,
        )
        .unwrap();
        assert_eq!(run.public_map().unwrap().boss, Some(expected));
    }
}

#[test]
fn i9n_standard_map_and_boss_preserved_through_neow_followups_and_relic_after_obtain() {
    let mut saw_card_child = false;
    let mut saw_potion_child = false;
    let mut saw_selection_child = false;
    let mut saw_relic_after_obtain = false;

    for seed in 1u64..=128 {
        let base = standard_run(Character::Silent, 0, true, seed);
        let initial_map = base.public_map().expect("map at Neow");
        let decision = base.decision().unwrap();
        for candidate in &decision.candidates {
            let Some(offer) = &candidate.neow_offer else { continue };
            let wants_child = matches!(
                offer.reward,
                NeowReward::ThreeCards
                    | NeowReward::ThreeRareCards
                    | NeowReward::ThreeUncommonColorless
                    | NeowReward::RareColorless
                    | NeowReward::ThreePotions
                    | NeowReward::RemoveOne
                    | NeowReward::RemoveTwo
                    | NeowReward::UpgradeOne
                    | NeowReward::TransformOne
                    | NeowReward::TransformTwo
                    | NeowReward::BossSwap
                    | NeowReward::CommonRelic
                    | NeowReward::RareRelic
            );
            if !wants_child {
                continue;
            }
            let is_relic_reward = matches!(
                offer.reward,
                NeowReward::BossSwap | NeowReward::CommonRelic | NeowReward::RareRelic
            );
            let mut run = base.clone();
            run.step(&candidate.action).unwrap();
            let followup = run.decision().unwrap();
            let room_kind = followup.room.as_ref().unwrap().kind;
            assert_eq!(
                run.public_map().as_ref(),
                Some(&initial_map),
                "seed={seed} reward={:?}: map must remain identical after Neow choice",
                offer.reward
            );
            assert!(run.public_map().unwrap().current.is_none());

            if is_relic_reward {
                if room_kind != RoomViewKind::Map || followup.selection.is_some() {
                    saw_relic_after_obtain = true;
                }
            } else if room_kind == RoomViewKind::CardReward {
                saw_card_child = true;
            } else if room_kind == RoomViewKind::Rewards {
                saw_potion_child = true;
            } else if followup.selection.is_some() {
                saw_selection_child = true;
            }

            // Finish the follow-up screen(s) and confirm the exact same map reaches RoomViewKind::Map.
            for _ in 0..12 {
                let d = run.decision().unwrap();
                if d.room.as_ref().unwrap().kind == RoomViewKind::Map && d.selection.is_none() {
                    break;
                }
                assert_eq!(run.public_map().as_ref(), Some(&initial_map));
                assert!(run.public_map().unwrap().current.is_none());
                let action = d.candidates[0].action.clone();
                run.step(&action).unwrap();
            }
            assert_eq!(run.decision().unwrap().room.unwrap().kind, RoomViewKind::Map);
            assert_eq!(run.public_map().as_ref(), Some(&initial_map));
        }
        if saw_card_child && saw_potion_child && saw_selection_child && saw_relic_after_obtain {
            break;
        }
    }
    assert!(saw_card_child, "must exercise a Neow card-reward follow-up");
    assert!(saw_potion_child, "must exercise a Neow potion-reward follow-up");
    assert!(saw_selection_child, "must exercise a Neow deck-selection follow-up");
    assert!(saw_relic_after_obtain, "must exercise a Neow relic after_obtain follow-up");
}

#[test]
fn i9n_disjoint_rng_gives_exact_run_state_and_decision_equality_vs_pre_i9n_order() {
    let mut immediate_paths = 0usize;
    let mut followup_paths = 0usize;

    for character in ALL_CHARACTERS {
        for ascension in [0u8, 20] {
            for seed in 1u64..=12 {
                let new_base = standard_run(character, ascension, true, seed);
                let pre_base = pre_i9n_standard_run(character, ascension, true, seed);

                // Neow initial decisions (candidates, offers, player, deck, relics) must be identical.
                assert_eq!(
                    new_base.decision().unwrap(),
                    pre_base.decision().unwrap(),
                    "{character:?} A{ascension} seed={seed}: initial Neow decision must match pre-i9n order"
                );

                // Exercise all 4 Neow categories (covering immediate rewards, card/potion/selection follow-ups,
                // and BossSwap / relic after_obtain chains).
                let candidate_count = new_base.decision().unwrap().candidates.len();
                for choice_idx in 0..candidate_count {
                    let mut new_run = new_base.clone();
                    let mut pre_run = pre_base.clone();

                    let action = new_run.decision().unwrap().candidates[choice_idx].action.clone();
                    let new_tr = new_run.step(&action).unwrap();
                    let pre_tr = pre_run.step(&action).unwrap();
                    assert_eq!(new_tr, pre_tr);

                    let first_d = new_run.decision().unwrap();
                    if first_d.room.as_ref().unwrap().kind == RoomViewKind::Map
                        && first_d.selection.is_none()
                    {
                        immediate_paths += 1;
                    } else {
                        followup_paths += 1;
                    }

                    // Drive any follow-up screen(s) to RoomViewKind::Map, asserting equal decisions at every step.
                    for _ in 0..16 {
                        let nd = new_run.decision().unwrap();
                        let pd = pre_run.decision().unwrap();
                        assert_eq!(
                            nd, pd,
                            "{character:?} A{ascension} seed={seed} choice={choice_idx}: decision diverged"
                        );
                        if nd.room.as_ref().unwrap().kind == RoomViewKind::Map
                            && nd.selection.is_none()
                        {
                            break;
                        }
                        let next_action = nd.candidates[0].action.clone();
                        assert_eq!(
                            new_run.step(&next_action).unwrap(),
                            pre_run.step(&next_action).unwrap()
                        );
                    }

                    // Exact RunState equality (including RunRng counter maps, Act 1 map, boss, deck, relics,
                    // potions, HP, gold, history) and equal next public decision on the Map screen!
                    assert!(
                        new_run == pre_run,
                        "{character:?} A{ascension} seed={seed} choice={choice_idx}: post-Neow Run/RunState diverged from pre-i9n order"
                    );
                    assert_eq!(new_run.public_map(), pre_run.public_map());
                    assert_eq!(new_run.decision().unwrap(), pre_run.decision().unwrap());
                }
            }
        }
    }
    assert!(immediate_paths > 0, "must test immediate Neow choices");
    assert!(followup_paths > 0, "must test Neow follow-up paths");
}

#[test]
fn i9n_legacy_profiles_keep_no_map_at_neow() {
    let mut profile = CreationProfile::experienced();
    profile.neow_eligible = false;
    let legacy_cases = [
        (Character::Ironclad, RoomScenario::M9IroncladAct3),
        (Character::Ironclad, RoomScenario::M10IroncladHeart),
        (Character::Silent, RoomScenario::M12SilentAct1),
        (Character::Defect, RoomScenario::M17DefectAct1),
        (Character::Watcher, RoomScenario::M22WatcherAct1),
    ];
    for (character, scenario) in legacy_cases {
        let run = Run::new_room_scenario(
            RunConfig { character, ascension: 0 },
            profile.clone(),
            RunRng::new(seed_root(7), Partition::Test, 0),
            scenario,
        )
        .unwrap();
        assert_eq!(run.decision().unwrap().room.unwrap().kind, RoomViewKind::Neow);
        assert!(
            run.public_map().is_none(),
            "legacy scenario {scenario:?} must stay unchanged with map=None at Neow"
        );
        // Taking Neow still creates the Act 1 map on legacy profiles.
        let mut stepped = run;
        let id = stepped.decision().unwrap().candidates[0].id;
        stepped.step(&GameAction::Choose(id)).unwrap();
        assert!(
            stepped.public_map().is_some(),
            "legacy scenario {scenario:?} creates map after Neow"
        );
        assert!(!rooms::is_standard(stepped.state()));
    }
}
