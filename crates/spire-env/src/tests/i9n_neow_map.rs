use crate::*;
use spire_core::{combat::rng::Partition, content::Character};

fn field_index(spec: &serde_json::Value, group: &str, field: &str) -> usize {
    spec["tensors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == group)
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .position(|f| f == field)
        .unwrap()
}

fn assert_neow_map_published(obs: &RunObservation, spec: &serde_json::Value, expected_room: &str) {
    let context = obs.group("context").unwrap();
    let room_col = field_index(spec, "context", "room_kind");
    let boss_col = field_index(spec, "context", "map_boss");
    let winged_col = field_index(spec, "context", "winged_moves");
    let room_vocab = spec["vocabularies"]["room"].as_array().unwrap();
    let encounter_vocab = spec["vocabularies"]["encounter"].as_array().unwrap();

    assert_eq!(context.known[room_col], 1);
    assert_eq!(
        room_vocab[context.values[room_col] as usize].as_str().unwrap(),
        expected_room
    );
    assert_eq!(context.known[boss_col], 1, "context.map_boss must be known at {expected_room}");
    let boss_name = encounter_vocab[context.values[boss_col] as usize].as_str().unwrap();
    assert!(
        matches!(boss_name, "guardian" | "hexaghost" | "slime_boss"),
        "expected Act 1 boss at {expected_room}, got {boss_name}"
    );
    assert_eq!(context.known[winged_col], 1);
    assert_eq!(context.values[winged_col], 0);

    let map_nodes = obs.group("map_nodes").unwrap();
    let map_edges = obs.group("map_edges").unwrap();
    let current_node = obs.group("current_node").unwrap();
    let node_count = map_nodes.occupied.as_ref().unwrap().iter().filter(|&&v| v == 1).count();
    let edge_count = map_edges.occupied.as_ref().unwrap().iter().filter(|&&v| v == 1).count();
    assert!(node_count > 10, "expected full Act 1 map nodes at {expected_room}, got {node_count}");
    assert!(edge_count > 10, "expected full Act 1 map edges at {expected_room}, got {edge_count}");
    assert_eq!(current_node.known[0], 0, "current_node must be unknown before first map move");
    assert_eq!(current_node.values[0], -1, "current_node value must be -1 before first map move");
}

#[test]
fn i9n_standard_dense_and_compact_publish_map_and_boss_at_neow_and_followup() {
    let dense_spec = standard_run_observation_spec(&RunCapacities::standard_default())
        .unwrap()
        .descriptor();
    let compact_spec = standard_compact_run_observation_spec(&RunCapacities::standard_compact())
        .unwrap()
        .descriptor();

    for character in [Character::Ironclad, Character::Silent, Character::Defect, Character::Watcher] {
        for (compact, spec) in [(false, &dense_spec), (true, &compact_spec)] {
            let mut config = StandardRunConfig::new(character, 0, Partition::Test);
            if compact {
                config.capacities = RunCapacities::standard_compact();
            }
            config.record_replay = true;
            let layout = if compact {
                RunObservationLayout::Compact
            } else {
                RunObservationLayout::Dense
            };
            let mut session = RunSession::new_standard_with_layout(config, layout).unwrap();
            let initial = session.reset(Some(42)).unwrap();
            assert_neow_map_published(&initial.observation, spec, "neow");

            // Verify both a Neow child screen (category 0) and a BossSwap relic after_obtain follow-up
            // (category 3, e.g. Astrolabe / Empty Cage / Calling Bell / Tiny House / Pandora's Box).
            if character == Character::Ironclad {
                let mut saw_child_followup = false;
                let mut saw_relic_after_obtain = false;
                for seed in 1u64..=128 {
                    for action_idx in [0i64, 3i64] {
                        let b0 = session.reset(Some(seed)).unwrap();
                        assert_neow_map_published(&b0.observation, spec, "neow");
                        let boss0 = b0.observation.group("context").unwrap().values
                            [field_index(spec, "context", "map_boss")];
                        let nodes0 = b0.observation.group("map_nodes").unwrap().clone();
                        let edges0 = b0.observation.group("map_edges").unwrap().clone();
                        let r1 = session.step(b0.token, RunActionIndex(action_idx)).unwrap();
                        let ctx1 = r1.boundary.observation.group("context").unwrap();
                        let room1 = spec["vocabularies"]["room"].as_array().unwrap()
                            [ctx1.values[field_index(spec, "context", "room_kind")] as usize]
                            .as_str()
                            .unwrap();
                        let sel_count = r1
                            .boundary
                            .observation
                            .group("selection")
                            .unwrap()
                            .occupied
                            .as_ref()
                            .unwrap()
                            .iter()
                            .filter(|&&v| v == 1)
                            .count();
                        if room1 != "map" || sel_count > 0 {
                            assert_neow_map_published(&r1.boundary.observation, spec, room1);
                            assert_eq!(
                                ctx1.values[field_index(spec, "context", "map_boss")],
                                boss0
                            );
                            assert_eq!(r1.boundary.observation.group("map_nodes").unwrap(), &nodes0);
                            assert_eq!(r1.boundary.observation.group("map_edges").unwrap(), &edges0);
                            if action_idx == 0 {
                                saw_child_followup = true;
                            } else {
                                saw_relic_after_obtain = true;
                            }
                        }
                    }
                    if saw_child_followup && saw_relic_after_obtain {
                        break;
                    }
                }
                assert!(saw_child_followup, "compact={compact}: must exercise a Neow child follow-up");
                assert!(
                    saw_relic_after_obtain,
                    "compact={compact}: must exercise a Neow relic after_obtain follow-up"
                );
            }
        }
    }
}

#[test]
fn i9n_standard_map_nodes_capacity_faults_at_reset() {
    let mut config = StandardRunConfig::new(Character::Silent, 0, Partition::Test);
    config.capacities.map_nodes = 1;
    let mut session = RunSession::new_standard(config).unwrap();
    let err = session.reset(Some(22)).unwrap_err();
    assert!(
        matches!(err, RunSessionError::Capacity { group: "map_nodes", capacity: 1, .. }),
        "expected map_nodes capacity fault at reset, got {err:?}"
    );
}

#[test]
fn i9n_combat_public_root_digest_pinned_and_unchanged() {
    // Deterministic Standard Ironclad A0 seed 42 (short Neow, first legal moves to floor-1 combat).
    // Because i9n changes no RNG draws or post-Neow state, this combat PublicRoot digest matches base ff6aef0.
    let mut config = StandardRunConfig::new(Character::Ironclad, 0, Partition::Test);
    config.creation.neow = StandardNeow::Short;
    let mut session = RunSession::new_standard(config).unwrap();
    let mut b = session.reset(Some(42)).unwrap();
    for _ in 0..8 {
        if session.public_root().is_ok() {
            break;
        }
        let idx = b.observation.action_mask.iter().position(|&v| v != 0).unwrap();
        b = session.step(b.token, RunActionIndex(idx as i64)).unwrap().boundary;
    }
    let root = session.public_root().expect("must reach floor-1 combat PublicRoot");
    let digest = crate::combat_policy::hex(&root.digest());
    assert_eq!(
        digest,
        "2e28beb1f95cc6b3cb581bea0fcdc2e40febc200b6b49265d9bced21dd07368f",
        "PublicRoot digest at floor-1 combat must match base ff6aef0"
    );
}
