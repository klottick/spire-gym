//! M36 freeze (design §3.8, F-a): the semantic episode digest (I3) and the pinned tables. A pin may change only through
//! the change protocol in `docs/delivery.md` ("Freeze and change protocol"): bump the affected rules id, re-pin here and
//! in `m36_heart.rs`, update the pre-existing pins and add a `CHANGES.md` entry.
use super::m35_r2::r1;
use crate::*;
use sha2::{Digest, Sha256};
use spire_core::{combat::rng::Partition, content::Character};

/// Canonical bytes of one public observation: each group in published (descriptor) order as key, shape, values (i64 LE),
/// `known`, the occupied flag and rows; then the action mask. Integers only; no record bytes.
pub(super) fn hash_run_observation(h: &mut Sha256, o: &RunObservation) {
    for g in &o.groups {
        h.update(g.key.as_bytes()); h.update([0]);
        h.update((g.shape.len() as u64).to_le_bytes());
        for d in &g.shape { h.update((*d as u64).to_le_bytes()); }
        for v in &g.values { h.update(v.to_le_bytes()); }
        h.update(g.known.iter().map(|k| *k as u8).collect::<Vec<_>>());
        match &g.occupied { None => h.update([0]), Some(rows) => { h.update([1]); h.update(rows.iter().map(|r| *r as u8).collect::<Vec<_>>()); } }
    }
    h.update(b"action_mask"); h.update(o.action_mask.iter().map(|m| *m as u8).collect::<Vec<_>>());
}

/// The per-episode semantic digest: for every accepted step, the boundary the policy acted on, then the step tuple
/// `(action index, reward, terminal)`; finally the terminal (or last) boundary. Steps, terminal and return are pinned beside it.
pub(super) struct EpisodeDigest { h: Sha256, pub(super) steps: usize, pub(super) ret: i64 }
impl EpisodeDigest {
    pub(super) fn new(surface: &str) -> Self { let mut h = Sha256::new(); h.update(surface.as_bytes()); h.update([0]); Self { h, steps: 0, ret: 0 } }
    pub(super) fn boundary(&mut self, o: &RunObservation) { self.h.update(b"B"); hash_run_observation(&mut self.h, o); }
    /// Raw tensor bytes (legacy combat-v1 rows), in descriptor order.
    pub(super) fn bytes(&mut self, tag: &str, bytes: &[u8]) { self.h.update(b"T"); self.h.update(tag.as_bytes()); self.h.update([0]); self.h.update((bytes.len() as u64).to_le_bytes()); self.h.update(bytes); }
    pub(super) fn step(&mut self, action: i64, reward: i64, terminal: &str) {
        self.h.update(b"S"); self.h.update(action.to_le_bytes()); self.h.update(reward.to_le_bytes()); self.h.update(terminal.as_bytes()); self.h.update([0]);
        self.steps += 1; self.ret += reward;
    }
    /// combat-v1 rewards are f32: the tuple carries the bit pattern; the return accumulates milli-reward units.
    pub(super) fn step_f32(&mut self, action: i64, reward: f32, terminal: &str) {
        self.h.update(b"S"); self.h.update(action.to_le_bytes()); self.h.update(reward.to_bits().to_le_bytes()); self.h.update(terminal.as_bytes()); self.h.update([0]);
        self.steps += 1; self.ret += (f64::from(reward) * 1000.0).round() as i64;
    }
    pub(super) fn finish(self) -> String { self.h.finalize().iter().map(|b| format!("{b:02x}")).collect() }
}

/// One pinned episode: `(name, seed, steps, terminal, return, semantic digest)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pin { pub name: &'static str, pub seed: u64, pub steps: usize, pub terminal: &'static str, pub ret: i64, pub digest: &'static str }

/// The 8 from-start Heart routes, asserted inside `m36_heart::m36_heart_acceptance` (I2, Mn5).
pub(super) const HEART_PINS: &[Pin] = &[
    Pin { name: "Ironclad-A0", seed: 0xb0, steps: 326, terminal: "HeartVictory", ret: 200, digest: "a6c6dc907420ea4397c79580ddefefddde725fd4512ec0ad0c1c754fa53baaab" },
    Pin { name: "Ironclad-A20", seed: 0xb8, steps: 345, terminal: "HeartVictory", ret: 201, digest: "808705aa1bf233ce77de073b726e192222d383023d1d7b4e937040818fc03fd1" },
    Pin { name: "Silent-A0", seed: 0xb1, steps: 331, terminal: "HeartVictory", ret: 200, digest: "1359b06d9b48956d0bbf066efa2e1f27a91e6d148378b1cd93d1102e003ebef1" },
    Pin { name: "Silent-A20", seed: 0xb9, steps: 333, terminal: "HeartVictory", ret: 201, digest: "baba8044ce1cd7a402fe9191d9ba07c3fda362c0858f5ce5b344f41d75e46965" },
    Pin { name: "Defect-A0", seed: 0xb2, steps: 309, terminal: "HeartVictory", ret: 200, digest: "0cfa6bda509d8cbff02889a290e0e15995bdbe63a4f2a543cbfaef6630b6a467" },
    Pin { name: "Defect-A20", seed: 0xba, steps: 329, terminal: "HeartVictory", ret: 201, digest: "5d2631b176c940e48c0a13acdcd689e1fa9ecb9ef9ea0f5f22fc7518dee4ee38" },
    Pin { name: "Watcher-A0", seed: 0xb3, steps: 351, terminal: "HeartVictory", ret: 200, digest: "3ef4f9ead86f648edab89fa97301e1d32804982649397b0eaff72dd8cc7cc4b9" },
    Pin { name: "Watcher-A20", seed: 0xbb, steps: 419, terminal: "HeartVictory", ret: 201, digest: "5651ed4ed78cccc3a086298d0f443ca1b3090bed69cb5fc16d82ea549244e201" },
];

fn hex(bytes: [u8; 32]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
const CHANGE_PROTOCOL: &str = "a frozen identity changed: follow the change protocol in docs/delivery.md (\"Freeze and change protocol\"): \
bump the affected rules/schema id, re-pin m36_freeze.rs and the Heart pins, update the pre-existing pins \
(src/tests/m34s_records.rs:29-31, tests/run_m25_schema.rs:49-74, tests/card_metadata.rs:15-35, src/tests/standard_vocab*) and add a CHANGES.md entry";

/// F-a (design §3.8, I4): every frozen surface's ids, capacity preset and descriptor fingerprints.
#[test]
fn frozen_identities() {
    let fp = |spec: Result<RunObservationSpec, RunSessionError>| hex(spec.unwrap().fingerprint());
    let standard_caps = RunCapacities::standard_default();
    let metadata = card_metadata_descriptor();
    let entry_resources = combat_entry_resources_descriptor();
    let actual: Vec<(&str, String)> = vec![
        // Standard family
        ("standard.observation_schema", RUN_OBSERVATION_STANDARD_SCHEMA_ID.into()),
        ("standard.observation_fingerprint", fp(standard_run_observation_spec(&standard_caps))),
        ("standard.rules", crate::run_session::RUN_RULES_ID_STANDARD.into()),
        ("standard.content", crate::run_session::RUN_CONTENT_ID_STANDARD.into()),
        ("standard.record", crate::run_session::RUN_RECORD_SCHEMA_ID_STANDARD.into()),
        ("standard.reward", crate::run_session::RUN_REWARD_ID.into()),
        ("standard.seed_adapter", RUN_SEED_ADAPTER_ID.into()),
        ("standard.rng", spire_core::combat::rng::RNG_CONTRACT_ID.into()),
        ("standard.capacity_preset", crate::run_schema_standard::STANDARD_CAPACITY_PRESET_ID.into()),
        ("standard.vocabulary_manifest", crate::run_schema_standard::STANDARD_VOCAB_MANIFEST_ID.into()),
        ("standard.combat_view", crate::combat_policy::STANDARD_COMBAT_VIEW_ID.into()),
        ("standard.combat_view_fingerprint", fp(crate::combat_policy::standard_combat_observation_spec(&standard_caps))),
        ("standard.combat_profile", STANDARD_COMBAT_PROFILE_ID.into()),
        ("standard.combat_catalog_schema", STANDARD_COMBAT_CATALOG_SCHEMA_ID.into()),
        ("standard.combat_reward", COMBAT_TRAINING_REWARD_ID.into()),
        ("standard.position", spire_core::combat::position::POSITION_SCHEMA_ID.into()),
        ("standard.belief", PUBLIC_BELIEF_ID.into()),
        ("standard.search", PUBLIC_SEARCH_ID.into()),
        ("standard.knowledge", PUBLIC_KNOWLEDGE_ID.into()),
        // M38e opt-in compact Standard observation (frozen from the M38e merge)
        ("standard.compact_observation_schema", RUN_OBSERVATION_STANDARD_COMPACT_SCHEMA_ID.into()),
        ("standard.compact_observation_fingerprint", fp(standard_compact_run_observation_spec(&RunCapacities::standard_compact()))),
        ("standard.compact_capacity_preset", STANDARD_COMPACT_CAPACITY_PRESET_ID.into()),
        ("standard.compact_combat_view", STANDARD_COMBAT_COMPACT_VIEW_ID.into()),
        ("standard.compact_combat_bounds_preset", StandardCombatCapacityPreset::Bounds.as_str().into()),
        ("standard.compact_combat_bounds_fingerprint", fp(standard_compact_combat_observation_spec(&RunCapacities::standard_combat_compact(), StandardCombatCapacityPreset::Bounds))),
        ("standard.compact_combat_play_preset", StandardCombatCapacityPreset::Play.as_str().into()),
        ("standard.compact_combat_play_fingerprint", fp(standard_compact_combat_observation_spec(&RunCapacities::standard_combat_compact_play(), StandardCombatCapacityPreset::Play))),
        // Card metadata
        ("card_metadata.schema", CARD_METADATA_SCHEMA_ID.into()),
        ("card_metadata.fingerprint", metadata["fingerprint"].as_str().unwrap().into()),
        ("entry_resources.schema", COMBAT_ENTRY_RESOURCES_SCHEMA_ID.into()),
        ("entry_resources.fingerprint", entry_resources["fingerprint"].as_str().unwrap().into()),
        // M9 Run-v1
        ("m9.observation_schema", RUN_OBSERVATION_SCHEMA_ID.into()),
        ("m9.observation_fingerprint", fp(run_observation_spec(&RunCapacities::m9_default()))),
        ("m9.rules", RUN_RULES_ID.into()),
        ("m9.content", crate::run_session::RUN_CONTENT_ID.into()),
        ("m9.record", RUN_RECORD_SCHEMA_ID.into()),
        // M10 Heart Run-v2
        ("m10.observation_schema", RUN_OBSERVATION_M10_SCHEMA_ID.into()),
        ("m10.observation_fingerprint", fp(m10_run_observation_spec(&RunCapacities::m10_default()))),
        ("m10.rules", RUN_RULES_ID_M10.into()),
        ("m10.content", RUN_CONTENT_ID_M10.into()),
        ("m10.record", RUN_RECORD_SCHEMA_ID_M10.into()),
        // M10 policy Run-v3 and the Gym66 views (Gym66 reports the M10 rules id)
        ("m10_policy.observation_schema", RUN_OBSERVATION_POLICY_SCHEMA_ID.into()),
        ("m10_policy.observation_fingerprint", fp(policy_run_observation_spec(&RunCapacities::m10_default()))),
        ("m10_policy.record", RUN_RECORD_SCHEMA_ID_POLICY.into()),
        ("gym66.view_v1", COMBAT_POLICY_VIEW_ID.into()),
        ("gym66.view_v1_fingerprint", fp(combat_policy_observation_spec())),
        ("gym66.view_v2", COMBAT_POLICY_VIEW_V2_ID.into()),
        ("gym66.view_v2_fingerprint", fp(combat_policy_observation_spec_v2())),
        ("gym66.profile_v1", COMBAT_TRAINING_PROFILE_ID.into()),
        ("gym66.profile_v2", COMBAT_TRAINING_PROFILE_V2_ID.into()),
        ("gym66.content_v1", COMBAT_TRAINING_CONTENT_ID.into()),
        ("gym66.content_v2", COMBAT_TRAINING_CONTENT_V2_ID.into()),
        ("gym66.reward", COMBAT_TRAINING_REWARD_ID.into()),
        // Legacy combat-v1 (no rules id: CHANGES.md entry and re-pin)
        ("combat_v1.observation_schema", OBSERVATION_SCHEMA_ID.into()),
        ("combat_v1.observation_fingerprint", hex(observation_spec().fingerprint())),
        ("combat_v1.record", RECORD_SCHEMA_ID.into()),
        ("combat_v1.seed_adapter", SEED_ADAPTER_ID.into()),
        ("combat_v1.content", spire_core::combat::CONTENT_ID.into()),
    ];
    let actual: Vec<(&str, &str)> = actual.iter().map(|(k, v)| (*k, v.as_str())).collect();
    assert_eq!(actual, FROZEN_IDENTITIES, "{CHANGE_PROTOCOL}");
}

/// Values at base 09b8fc81 + M36 (each fingerprint equals its pre-existing pin; Mn4).
pub(super) const FROZEN_IDENTITIES: &[(&str, &str)] = &[
    ("standard.observation_schema", "spire-gym-standard-run-observation-v1"),
    ("standard.observation_fingerprint", "bf8e1d111bbf2171594231b99d8d6b701244249abfbb90a11e86c4b4a405f7ae"),
    ("standard.rules", "spire-gym-native-standard-rules-v10"),
    ("standard.content", "spire-gym-standard-content-v1"),
    ("standard.record", "spire-gym-standard-run-replay-v1"),
    ("standard.reward", "spire-gym-floor-key-terminal-reward-v1"),
    ("standard.seed_adapter", "spire-gym-run-u64-le-v1"),
    ("standard.rng", "spire-lab-rng-hmac-sha256-v1"),
    ("standard.capacity_preset", "standard-default-v1"),
    ("standard.vocabulary_manifest", "standard-vocab-v1"),
    ("standard.combat_view", "spire-gym-standard-combat-view-v1"),
    ("standard.combat_view_fingerprint", "5d8147e13ded030c7faa501a8202eb2588915c2e1330b30cac5b06afc9f9916e"),
    ("standard.combat_profile", "standard-combat-v1"),
    ("standard.combat_catalog_schema", "spire-gym-standard-combat-catalog-v1"),
    ("standard.combat_reward", "spire-gym-combat-outcome-reward-v1"),
    ("standard.position", "spire-gym-combat-position-v1"),
    ("standard.belief", "spire-gym-public-belief-v1"),
    ("standard.search", "spire-gym-public-search-v1"),
    ("standard.knowledge", "spire-gym-public-knowledge-v1"),
    ("standard.compact_observation_schema", "spire-gym-standard-run-observation-compact-v1"),
    ("standard.compact_observation_fingerprint", "633b9424be5070a2890b01725949447badba919c5c8c5bd798922f8c2d2a2b2d"),
    ("standard.compact_capacity_preset", "standard-compact-v1"),
    ("standard.compact_combat_view", "spire-gym-standard-combat-view-compact-v1"),
    ("standard.compact_combat_bounds_preset", "standard-combat-compact-v1"),
    ("standard.compact_combat_bounds_fingerprint", "49cd162afb9710bc6a27ed78eb6ef6dd84af83ae20317e0fffb106b5963ec3e8"),
    ("standard.compact_combat_play_preset", "standard-combat-compact-play-v1"),
    ("standard.compact_combat_play_fingerprint", "fbfade07003bd64ad6071243ec3a52e23413c88c5758ca702a515945935439ae"),
    ("card_metadata.schema", "spire-lab-card-metadata-v1"),
    ("card_metadata.fingerprint", "effbb810d345e906f6e20b47bd972e35d72ef48141378d54bd28b54afac5f406"),
    ("entry_resources.schema", "spire-lab-combat-entry-resources-v1"),
    ("entry_resources.fingerprint", "4eafca3b0089e15735fb6aef24d594a084030438daa9738a1ac8cf6eab75dc5a"),
    ("m9.observation_schema", "spire-gym-run-observation-v1"),
    ("m9.observation_fingerprint", "270163f700c7ca19556898d14c22ca8d641b0ef6f5c757d80d0ca7983989981c"),
    ("m9.rules", "spire-gym-native-m9-rules-v7"),
    ("m9.content", "spire-gym-m9-ironclad-a0-captured-v1"),
    ("m9.record", "spire-gym-run-replay-v1"),
    ("m10.observation_schema", "spire-gym-run-observation-v2"),
    ("m10.observation_fingerprint", "dccc7624c45898bc33e3fa682b620fd78ce70fe558d6db7624a888a7ed068c21"),
    ("m10.rules", "spire-gym-native-m10-rules-v6"),
    ("m10.content", "spire-gym-m10-ironclad-a0-captured-v1"),
    ("m10.record", "spire-gym-run-replay-v2"),
    ("m10_policy.observation_schema", "spire-gym-run-observation-v3"),
    ("m10_policy.observation_fingerprint", "28d92d89c437eea7fdc260240585bca466dee1fd74b9b3eb38513d2b34b0be64"),
    ("m10_policy.record", "spire-gym-run-replay-v3"),
    ("gym66.view_v1", "spire-gym-combat-policy-view-v1"),
    ("gym66.view_v1_fingerprint", "4c73f7de04d7b2875f473f8034c1cbacf984ea2d52d0a9428289c30cf1dff463"),
    ("gym66.view_v2", "spire-gym-combat-policy-view-v2"),
    ("gym66.view_v2_fingerprint", "5ba729fd1b10a067fb8fc5d777d78b47fc9526ec0af0030d6868a32b52a7824b"),
    ("gym66.profile_v1", "ironclad-combat-v1"),
    ("gym66.profile_v2", "ironclad-combat-v2"),
    ("gym66.content_v1", "spire-gym-ironclad-combat-content-v1"),
    ("gym66.content_v2", "spire-gym-ironclad-combat-content-v2"),
    ("gym66.reward", "spire-gym-combat-outcome-reward-v1"),
    ("combat_v1.observation_schema", "spire-lab-combat-observation-v1"),
    ("combat_v1.observation_fingerprint", "8fd66d212259d2bdd27139988a772e1a6c223f8d65524f38c74174a0d0843357"),
    ("combat_v1.record", "spire-lab-combat-reproduction-v1"),
    ("combat_v1.seed_adapter", "spire-lab-env-seed-sha256-v1"),
    ("combat_v1.content", "spire-lab-combat-reference-v2"),
];

fn run_terminal(t: Option<spire_core::run::RunTerminal>) -> String { t.map(|t| format!("{t:?}")).unwrap_or_else(|| "none".to_owned()) }
/// One `RunSession` episode under the R1 policy from `reset(Some(seed))`, to its terminal or `cap` steps.
fn run_episode(surface: &str, name: String, mut session: RunSession, seed: u64, cap: usize) -> (String, u64, usize, String, i64, String) {
    let mut d = EpisodeDigest::new(surface);
    let mut b = session.reset(Some(seed)).unwrap();
    let mut step = 0u64;
    while b.terminal.is_none() && d.steps < cap {
        step += 1;
        let index = r1(seed, step, &b.observation.action_mask);
        d.boundary(&b.observation);
        let r = session.step(b.token, RunActionIndex(index as i64)).unwrap();
        d.step(index as i64, i64::from(r.reward), &run_terminal(r.boundary.terminal));
        b = r.boundary;
    }
    d.boundary(&b.observation);
    let (steps, ret) = (d.steps, d.ret);
    (name, seed, steps, run_terminal(b.terminal), ret, d.finish())
}
fn gym66_episode(profile: &str, entry: &str, seed: u64) -> (String, u64, usize, String, i64, String) {
    // Owned gold is a v2 field.
    let (g0, g5) = if profile == COMBAT_TRAINING_PROFILE_V2_ID { (r#""gold":0,"#, r#""gold":5,"#) } else { ("", "") };
    let catalog = format!(r#"{{"profile_id":"{profile}","entries":[{{"id":"a","encounter":"cultist","hp":80,"max_hp":80,{g0}"deck":[{{"card":"strike","upgrades":0}},{{"card":"strike","upgrades":0}},{{"card":"defend","upgrades":0}},{{"card":"bash","upgrades":0}}],"relics":["burning_blood"],"potions":[null,null,null]}},{{"id":"b","encounter":"jaw_worm","hp":70,"max_hp":80,{g5}"deck":[{{"card":"strike","upgrades":0}},{{"card":"defend","upgrades":0}},{{"card":"anger","upgrades":1}}],"relics":[],"potions":[null,null,null]}}]}}"#);
    let mut session = CombatTrainingSession::new(CombatTrainingCatalog::from_json(catalog.as_bytes()).unwrap(), Partition::Test).unwrap();
    let mut d = EpisodeDigest::new(profile);
    let mut b = session.reset(Some(seed), Some(entry)).unwrap();
    let (mut step, mut end) = (0u64, "none");
    while end == "none" && d.steps < 400 {
        step += 1;
        let index = r1(seed, step, &b.observation.action_mask);
        d.boundary(&b.observation);
        let r = session.step(b.token, RunActionIndex(index as i64)).unwrap();
        end = if r.terminated { "terminated" } else if r.truncated { "truncated" } else { "none" };
        d.step(index as i64, i64::from(r.reward), end);
        b = r.boundary;
    }
    d.boundary(&b.observation);
    let (steps, ret) = (d.steps, d.ret);
    (format!("{profile}/{entry}"), seed, steps, end.to_owned(), ret, d.finish())
}
fn combat_v1_rows(d: &mut EpisodeDigest, rows: &DecisionRows) {
    for t in &rows.observations.tensors {
        let bytes: Vec<u8> = match &t.values { TensorValues::I32(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(), TensorValues::I8(v) => v.iter().map(|x| *x as u8).collect() };
        d.bytes(t.key, &bytes);
    }
}
fn combat_v1_episode(seed_byte: u8) -> (String, u64, usize, String, i64, String) {
    let mut t = super::support::template();
    t.hand = vec![CardSpec { kind: spire_core::combat::CardKind::Strike, upgraded: false }; 5];
    let pool = CombatPool::new(std::sync::Arc::new(ScenarioCatalog::new(vec![t]).unwrap()), PoolConfig { batch_size: 1, workers: 1, partition: Partition::Test, ..PoolConfig::default() }).unwrap();
    let mut d = EpisodeDigest::new(OBSERVATION_SCHEMA_ID);
    let mut rows = pool.reset_batch(&[0], &[ResetRequest { seed: Some(IntegerSeed::from_be_bytes(&[0x36, seed_byte]).unwrap()), scenario_id: None }]).unwrap().decisions;
    let (mut step, mut end) = (0u64, "none");
    while end == "none" && d.steps < 400 {
        step += 1;
        let mask = rows.observations.tensors.iter().find(|t| t.key == "action_mask").unwrap();
        let TensorValues::I8(mask) = &mask.values else { panic!("action_mask is i8") };
        let index = r1(u64::from(seed_byte), step, mask);
        combat_v1_rows(&mut d, &rows);
        let r = pool.step_batch(&[index as i64], &rows.tokens).unwrap();
        end = if r.terminated[0] { "terminated" } else if r.truncated[0] { "truncated" } else { "none" };
        d.step_f32(index as i64, r.rewards[0], end);
        rows = if end == "none" { r.current } else { r.finals };
    }
    combat_v1_rows(&mut d, &rows);
    let (steps, ret) = (d.steps, d.ret);
    pool.close().unwrap();
    (format!("combat-v1/{seed_byte}"), u64::from(seed_byte), steps, end.to_owned(), ret, d.finish())
}

/// F-a (design §3.8, I3): per-episode semantic digests over the Standard corpus (4 characters × {A0, A10, A20} × 2 seeds,
/// default creation, R1 policy, to the terminal or 3,000 steps) and short episodes on M9 Run-v1, M10 Heart Run-v2,
/// M10 policy Run-v3, Gym66 v1/v2 and combat-v1. The 8 Heart routes are pinned in `m36_heart_acceptance`.
#[test]
fn frozen_replay_digests() {
    let mut actual = Vec::new();
    for character in super::standard_traversal::CHARACTERS {
        for ascension in [0u8, 10, 20] {
            for seed in [0x36_01u64, 0x36_02] {
                let session = RunSession::new_standard(StandardRunConfig::new(character, ascension, Partition::Test)).unwrap();
                actual.push(run_episode("standard", format!("standard/{character:?}/A{ascension}"), session, seed, 3_000));
            }
        }
    }
    let legacy = |h: M9BossHistory, caps: RunCapacities| RunSessionConfig { character: Character::Ironclad, ascension: 0, partition: Partition::Test, boss_history: h, capacities: caps, record_replay: false };
    for seed in [61u64, 62] {
        actual.push(run_episode("m9-run-v1", "m9".into(), RunSession::new(legacy(M9BossHistory::TimeEaterUnseen, RunCapacities::m9_default())).unwrap(), seed, 600));
        actual.push(run_episode("m10-heart-run-v2", "m10".into(), RunSession::new_m10(legacy(M9BossHistory::AwakenedUnseen, RunCapacities::m10_default())).unwrap(), seed, 600));
        actual.push(run_episode("m10-policy-run-v3", "m10-policy".into(), RunSession::new_m10_policy(legacy(M9BossHistory::DonuDecaUnseen, RunCapacities::m10_default())).unwrap(), seed, 600));
    }
    for profile in [COMBAT_TRAINING_PROFILE_ID, COMBAT_TRAINING_PROFILE_V2_ID] {
        actual.push(gym66_episode(profile, "a", 71));
        actual.push(gym66_episode(profile, "b", 72));
    }
    actual.push(combat_v1_episode(1));
    actual.push(combat_v1_episode(2));
    let pins: Vec<String> = actual.iter().map(|(name, seed, steps, terminal, ret, digest)|
        format!("    (\"{name}\", {seed:#x}, {steps}, \"{terminal}\", {ret}, \"{digest}\"),")).collect();
    eprintln!("frozen_replay_digests:\n{}", pins.join("\n"));
    let actual: Vec<(&str, u64, usize, &str, i64, &str)> = actual.iter().map(|(n, s, k, t, r, d)| (n.as_str(), *s, *k, t.as_str(), *r, d.as_str())).collect();
    assert_eq!(actual, FROZEN_REPLAY_DIGESTS, "{CHANGE_PROTOCOL}");
}

/// `(episode, seed, steps, terminal, return, semantic digest)`; computed on the M36 candidate (base 09b8fc81). The
/// combat-v1 return is in milli-reward units.
pub(super) const FROZEN_REPLAY_DIGESTS: &[(&str, u64, usize, &str, i64, &str)] = &[
    ("standard/Ironclad/A0", 0x3601, 65, "Death", 3, "2bdac7ba70429f5ab823195339e028540af2aec14cb987e0eb8e2396f64575f6"),
    ("standard/Ironclad/A0", 0x3602, 56, "Death", 1, "2844390d88236d41a359e4d19d128af980d43004a02b51de02f664fbe1c5c6c7"),
    ("standard/Ironclad/A10", 0x3601, 54, "Death", 3, "11312cf57af362ca3ebfa53fe0efe2041cb614c9358462390b7b33e2c1bfa438"),
    ("standard/Ironclad/A10", 0x3602, 26, "Death", 0, "c8baea41f0b81a05ea6ca705a905306fd22b4fe6dad18e8a060b17ca868fcfbb"),
    ("standard/Ironclad/A20", 0x3601, 54, "Death", 3, "1ab09b3fa629aaa1afa611c3e6538950935cbd22ef1c3cf7dfaa046ce26410a0"),
    ("standard/Ironclad/A20", 0x3602, 26, "Death", 0, "152120e40d4560b49a99bdeb1a3225e20437144d3a222fb94bfa65b05461850b"),
    ("standard/Silent/A0", 0x3601, 95, "Death", 4, "de86bca91a6306e3bcd3e02899929166a924a34dbc2c9d63381b5f17b20e13fd"),
    ("standard/Silent/A0", 0x3602, 59, "Death", 1, "544657945591dd4ef5966918a79e36e898d946691371b542c7547f892f298310"),
    ("standard/Silent/A10", 0x3601, 45, "Death", 2, "4257a26ac6e3f083c53a114d0e34e5463091f0daf80560aaf66c6cc52cb1b8c9"),
    ("standard/Silent/A10", 0x3602, 28, "Death", 0, "3a50c17d90cd715a8b31c7ab2c89be8f5c95bd5bc6e683e4ba92c8826df89505"),
    ("standard/Silent/A20", 0x3601, 41, "Death", 2, "8c4c558cefd0b1216ff3ab16db7cf9fed5edc6666ea0f011991dfee181547305"),
    ("standard/Silent/A20", 0x3602, 28, "Death", 0, "dd04dc20e739c520810b8d2696ed390ef4a2e22a512e1c31fe5667e4981c230c"),
    ("standard/Defect/A0", 0x3601, 45, "Death", 2, "83f9c6a37cdbe36ad57b85e28647615f0760eca61d7c70ac725ecf237df6a47d"),
    ("standard/Defect/A0", 0x3602, 86, "Death", 6, "71c5ea0ffa04a647bdb47558cc8c131658104dfddffcd1417a820aedba3c4d27"),
    ("standard/Defect/A10", 0x3601, 61, "Death", 3, "f69d4fd0af3619c27cbacd7572a098acb83038b831efe34a39776f29e6fb7611"),
    ("standard/Defect/A10", 0x3602, 36, "Death", 0, "f3c2540127b9b49552d31b5551395b88df0f4d314b099250980a76f3a2aabafa"),
    ("standard/Defect/A20", 0x3601, 45, "Death", 2, "dbffefc900497ba1c4d6a03e2c318082cf2b6bf3fc7b6a198f6e611cb469e5c3"),
    ("standard/Defect/A20", 0x3602, 28, "Death", 0, "5f32a7aa8268957bfe4a7541e78b3a1bf41cc2eb475b2e0e294e81d35b2d6516"),
    ("standard/Watcher/A0", 0x3601, 41, "Death", 2, "669da44c67cd8d77dee3e40c0f238b0dbae99083251b0d65a610b6c59e5932a3"),
    ("standard/Watcher/A0", 0x3602, 26, "Death", 0, "e7b9eddd73fe4d4e2fbdb7be9336b6d83a81490923ecb9cc9997c9b5e239179f"),
    ("standard/Watcher/A10", 0x3601, 11, "Death", 0, "024019433f221e010748e2458755e3d137303e469bb353bbbc88b5e64fb2878a"),
    ("standard/Watcher/A10", 0x3602, 28, "Death", 0, "27a41085d011a749a7141b67df2fbb6437fd161f725f67f40152d39454c6cac1"),
    ("standard/Watcher/A20", 0x3601, 11, "Death", 0, "540ac42a0ca7a92cf04be5181f35196ba8c5b068ebc898a299b2e849524f1d09"),
    ("standard/Watcher/A20", 0x3602, 26, "Death", 0, "1794265c10c556045bde4ecda7bfe43e977e77839782567003e59a9303efd94c"),
    ("m9", 0x3d, 90, "Death", 11, "1b934716df37dbb533f4d365845a3ca8060f9fe61ae1f265da48286f47f80fc5"),
    ("m10", 0x3d, 36, "Death", 1, "09f1895faace4b8a09e588a5f898bf2777564dad3585941c50e913720f28ff8e"),
    ("m10-policy", 0x3d, 36, "Death", 1, "5a6143ff45e970b64b362527fc0099760bee9c650cbad8dac2fb15c082fc4a6b"),
    ("m9", 0x3e, 60, "Death", 12, "ddd2b08119d85fc3c68a1c7d0048681fe048630edf56e37dba89ad6eebc3f343"),
    ("m10", 0x3e, 45, "Death", 6, "bce35b68609f71c17a12df3ca6f8d0edc9494cdf1193751f15e802d21d81915d"),
    ("m10-policy", 0x3e, 45, "Death", 6, "0b79c8768bd4084ae55c12c67783d937c13c22d20d22539df24b41fa5c0c4b46"),
    ("ironclad-combat-v1/a", 0x47, 14, "terminated", 1, "94c4cb9294ee578674c89356ec4a27b64320e9cdc6bc4aa553a61604a01be754"),
    ("ironclad-combat-v1/b", 0x48, 11, "terminated", 1, "2591ac4cd9bc1741f0bf556ea0bcdc041a2bfdbc57de9840aa20544313863af0"),
    ("ironclad-combat-v2/a", 0x47, 14, "terminated", 1, "34cc39805b048bd1022d92ef6e181db07d2a63c7a41ecfc89e374b5b9938ca70"),
    ("ironclad-combat-v2/b", 0x48, 11, "terminated", 1, "52e525a54f3d97f19a710c3ceffab25f97cfba279691d0a1be6acc963cf97ab5"),
    ("combat-v1/1", 0x1, 13, "terminated", 1000, "8bac07c2b82a0defe113084ce38f0891a4e57452b1e4b2e3e580b057cd78c10c"),
    ("combat-v1/2", 0x2, 12, "terminated", 1000, "4a49dbd30b73bb0dabed2ddae62a7a30aac1afece3c9c46cc626d96b311d030b"),
];

/// spire-dtm (Option A, user decision 2026-11-30): every legacy frozen identity, fingerprint and replay digest
/// (M9, M10, M10-policy, Gym66 v1/v2, combat-v1) stays byte-identical to pre-dtm v1.2.6.
#[test]
fn dtm_legacy_frozen_identities_and_digests_unchanged() {
    const LEGACY_IDENTITIES: &[(&str, &str)] = &[
        ("m9.observation_schema", "spire-gym-run-observation-v1"),
        ("m9.observation_fingerprint", "270163f700c7ca19556898d14c22ca8d641b0ef6f5c757d80d0ca7983989981c"),
        ("m9.rules", "spire-gym-native-m9-rules-v7"),
        ("m9.content", "spire-gym-m9-ironclad-a0-captured-v1"),
        ("m9.record", "spire-gym-run-replay-v1"),
        ("m10.observation_schema", "spire-gym-run-observation-v2"),
        ("m10.observation_fingerprint", "dccc7624c45898bc33e3fa682b620fd78ce70fe558d6db7624a888a7ed068c21"),
        ("m10.rules", "spire-gym-native-m10-rules-v6"),
        ("m10.content", "spire-gym-m10-ironclad-a0-captured-v1"),
        ("m10.record", "spire-gym-run-replay-v2"),
        ("m10_policy.observation_schema", "spire-gym-run-observation-v3"),
        ("m10_policy.observation_fingerprint", "28d92d89c437eea7fdc260240585bca466dee1fd74b9b3eb38513d2b34b0be64"),
        ("m10_policy.record", "spire-gym-run-replay-v3"),
        ("gym66.view_v1", "spire-gym-combat-policy-view-v1"),
        ("gym66.view_v1_fingerprint", "4c73f7de04d7b2875f473f8034c1cbacf984ea2d52d0a9428289c30cf1dff463"),
        ("gym66.view_v2", "spire-gym-combat-policy-view-v2"),
        ("gym66.view_v2_fingerprint", "5ba729fd1b10a067fb8fc5d777d78b47fc9526ec0af0030d6868a32b52a7824b"),
        ("gym66.profile_v1", "ironclad-combat-v1"),
        ("gym66.profile_v2", "ironclad-combat-v2"),
        ("gym66.content_v1", "spire-gym-ironclad-combat-content-v1"),
        ("gym66.content_v2", "spire-gym-ironclad-combat-content-v2"),
        ("gym66.reward", "spire-gym-combat-outcome-reward-v1"),
        ("combat_v1.observation_schema", "spire-lab-combat-observation-v1"),
        ("combat_v1.observation_fingerprint", "8fd66d212259d2bdd27139988a772e1a6c223f8d65524f38c74174a0d0843357"),
        ("combat_v1.record", "spire-lab-combat-reproduction-v1"),
        ("combat_v1.seed_adapter", "spire-lab-env-seed-sha256-v1"),
        ("combat_v1.content", "spire-lab-combat-reference-v2"),
    ];
    for &(k, v) in LEGACY_IDENTITIES {
        assert!(FROZEN_IDENTITIES.contains(&(k, v)), "legacy identity changed: {k}");
    }
    const LEGACY_DIGESTS: &[(&str, u64, usize, &str, i64, &str)] = &[
        ("m9", 0x3d, 90, "Death", 11, "1b934716df37dbb533f4d365845a3ca8060f9fe61ae1f265da48286f47f80fc5"),
        ("m10", 0x3d, 36, "Death", 1, "09f1895faace4b8a09e588a5f898bf2777564dad3585941c50e913720f28ff8e"),
        ("m10-policy", 0x3d, 36, "Death", 1, "5a6143ff45e970b64b362527fc0099760bee9c650cbad8dac2fb15c082fc4a6b"),
        ("m9", 0x3e, 60, "Death", 12, "ddd2b08119d85fc3c68a1c7d0048681fe048630edf56e37dba89ad6eebc3f343"),
        ("m10", 0x3e, 45, "Death", 6, "bce35b68609f71c17a12df3ca6f8d0edc9494cdf1193751f15e802d21d81915d"),
        ("m10-policy", 0x3e, 45, "Death", 6, "0b79c8768bd4084ae55c12c67783d937c13c22d20d22539df24b41fa5c0c4b46"),
        ("ironclad-combat-v1/a", 0x47, 14, "terminated", 1, "94c4cb9294ee578674c89356ec4a27b64320e9cdc6bc4aa553a61604a01be754"),
        ("ironclad-combat-v1/b", 0x48, 11, "terminated", 1, "2591ac4cd9bc1741f0bf556ea0bcdc041a2bfdbc57de9840aa20544313863af0"),
        ("ironclad-combat-v2/a", 0x47, 14, "terminated", 1, "34cc39805b048bd1022d92ef6e181db07d2a63c7a41ecfc89e374b5b9938ca70"),
        ("ironclad-combat-v2/b", 0x48, 11, "terminated", 1, "52e525a54f3d97f19a710c3ceffab25f97cfba279691d0a1be6acc963cf97ab5"),
        ("combat-v1/1", 0x1, 13, "terminated", 1000, "8bac07c2b82a0defe113084ce38f0891a4e57452b1e4b2e3e580b057cd78c10c"),
        ("combat-v1/2", 0x2, 12, "terminated", 1000, "4a49dbd30b73bb0dabed2ddae62a7a30aac1afece3c9c46cc626d96b311d030b"),
    ];
    for row in LEGACY_DIGESTS {
        assert!(FROZEN_REPLAY_DIGESTS.contains(row), "legacy replay digest changed: {}", row.0);
    }
    // Live legacy Gym66 ironclad-combat-v2 session: only Neow's Lament is known=1; legacy combat/internal
    // relics (Burning Blood, Anchor, Red Skull, Self-Forming Clay) remain unknown (known=0, value=0).
    let legacy_catalog = r#"{"profile_id":"ironclad-combat-v2","entries":[{"id":"legacy","encounter":"cultist","hp":80,"max_hp":80,"gold":50,"deck":[{"card":"strike","upgrades":0},{"card":"defend","upgrades":0}],"relics":["burning_blood","neows_lament","anchor","red_skull","self_forming_clay"],"relic_counters":{"neows_lament":3},"potions":[null,null,null]}]}"#;
    let mut legacy = CombatTrainingSession::new(
        CombatTrainingCatalog::from_json(legacy_catalog.as_bytes()).unwrap(),
        Partition::Test,
    ).unwrap();
    let boundary = legacy.reset(Some(7), Some("legacy")).unwrap();
    let relics = boundary.observation.group("relics").unwrap();
    let cols = relics.shape[1];
    let spec = combat_policy_observation_spec_v2().unwrap().descriptor();
    let vocab = spec["vocabularies"]["relic"].as_array().unwrap();
    // Neow's Lament decrements 3 -> 2 on battle start; the other 4 stay unknown (known=0, value=0).
    let got: std::collections::BTreeMap<&str, (i8, i64)> = (0..5)
        .map(|r| {
            let name = vocab[relics.values[r * cols] as usize].as_str().unwrap();
            (name, (relics.known[r * cols + 1], relics.values[r * cols + 1]))
        })
        .collect();
    assert_eq!(
        got,
        std::collections::BTreeMap::from([
            ("anchor", (0, 0)),
            ("burning_blood", (0, 0)),
            ("neows_lament", (1, 2)),
            ("red_skull", (0, 0)),
            ("self_forming_clay", (0, 0)),
        ]),
        "legacy Gym66 counter encoding unchanged"
    );
}
