# Standard Run API (M34)

This is the public contract of the native `Standard` Run profile in spire-env and its Python transport. Standard covers
every character (Ironclad, Silent, Defect, Watcher), Ascension 0–20, Acts 1–4 and the Heart, with all M26–M33 content.
The milestone record, coverage ledger and reconciliation are in [M34](milestones/m34-run-api.md). The Rust core
(`crates/spire-core`) owns every rule and value. spire-env (`crates/spire-env`) owns the session, encoder, records and
checkpoints. Python (`crates/spire-python`, `python/spire_lab/gymnasium/run.py`) only transports them.

Status: Standard Run, public search, tactical starts and batching are integrated in PRs 96–102. M36 applies the
versioned contract freeze at its merge; see the [freeze and change protocol](delivery.md#freeze-and-change-protocol).
Source-grounded native acceptance and Python delivery are separate evidence grades. The verified post-merge Python
artifact identity and hashes are published in the private build packet and release records, not inferred from this
source contract.

## Identities

| Identity | Value |
| --- | --- |
| Profile (native / Python) | `RunProfile::Standard` / `profile="standard"` |
| Observation schema | `spire-gym-standard-run-observation-v1` |
| Observation fingerprint | SHA-256 over the canonical descriptor (`observation_spec()["fingerprint"]`); since M34s-a `bf8e1d111bbf2171594231b99d8d6b701244249abfbb90a11e86c4b4a405f7ae` (M34b: `efbc1253544a80c5c4a5b3a63cb8169a215229aaffa4ac2af5402252e195311a`; see [Records](#records-and-semantic-replay)) |
| Standard combat view | `spire-gym-standard-combat-view-v1`, fingerprint `5d8147e13ded030c7faa501a8202eb2588915c2e1330b30cac5b06afc9f9916e` ([below](#standard-combat-view-and-sessions)) |
| Compact Standard combat view (M39b, opt-in) | `spire-gym-standard-combat-view-compact-v1`; [preset fingerprints](#compact-standard-combat-view-m39b) |
| Standard combat sessions | profile `standard-combat-v1`, catalog `spire-gym-standard-combat-catalog-v1`, reward `spire-gym-combat-outcome-reward-v1` |
| Tactical starts (M34s-c) | position schema `spire-gym-combat-position-v1`; start labels `fresh_start`, `synthetic_position`, `reachable_recipe` (search branches: `branch`) ([below](#tactical-starts-m34s-c)) |
| Record schema | `spire-gym-standard-run-replay-v1` |
| Rules / content | `spire-gym-native-standard-rules-v10` (v1 until M34s-a; v2 for the autoplay free-play fix G-a4 and the Secret Technique/Weapon candidate order R-a1; v3 in M34s-b for the grid order of combat-local copies, I1-c, and the Stasis roll mapping, R1-b; v4 for the spire-3xq combat fixes; v5 for spire-0kr, The Courier's in-place restock, the Circlet shop price and duplicate-Circlet stacking; v6 for spire-d8g: victory effects on a Smoke Bomb escape; target-independent card costs, so every effect that reads a card's cost also sees it when no enemy is targetable, as in the original (CHANGES lists the effects); Time Warp's 12th card played by Distilled Chaos, directly or through a card it played, and the cleanup of cancelled queued cards; Meat on the Bone's threshold before the victory heals; Omamori on event transforms; an enemy dies once; Tomb of Lord Red Mask's gold with Ectoplasm; The Boot before the Heart's Invincible cap; queued repeats waiting behind an open selection; Nightmare after a start-of-turn Scry; and retained cards restored before end-of-turn exhaust effects; v7 for spire-d4h copy and top-card autoplay ordering; v8 for spire-sjh Slow and energy handling; v9 for deferred bounds and FTL damage; v10 for spire-dww, a seen Bronze Automaton in the creation profile, and spire-k79, up to 32,767 card identities per combat; see [CHANGES](../CHANGES.md)) / `spire-gym-standard-content-v1` |
| Reward / seed adapter / RNG | `spire-gym-floor-key-terminal-reward-v1` / `spire-gym-run-u64-le-v1` / `spire-lab-rng-hmac-sha256-v1` |
| Capacity preset / vocabulary manifest | `standard-default-v1` / `standard-vocab-v1` |
| Compact observation (M38e, opt-in) | `spire-gym-standard-run-observation-compact-v1`, preset `standard-compact-v1`, fingerprint `633b9424be5070a2890b01725949447badba919c5c8c5bd798922f8c2d2a2b2d` at that preset ([below](#compact-observation-m38e)) |

A record replays only under the same identities. A gameplay change bumps the rules id in the same change.

## Creation and configuration

Native: `RunSession::new_standard(StandardRunConfig { character, ascension, partition, creation, capacities, record_replay })`.
`StandardRunConfig::new(character, ascension, partition)` uses the experienced creation profile, `RunCapacities::standard_default()`
and no recording. Python: `NativeRunSession(character, ascension, profile="standard", partition=..., creation=None,
capacities=None, record_replay=False)` or `RunEnv(..., profile="standard", creation=...)`.

`StandardCreation` has three fields:
- `neow`: `Full` or `Short`.
- `seen_bosses`: for each act, which of that act's three bosses have been seen.
- `stored_note`: the Note For Yourself card and its upgrades.

The default `StandardCreation::experienced()` is a full Neow, all bosses seen and Iron Wave+0. With all Act 3 bosses seen,
A20 fights two Act 3 bosses; with any unseen, it fights one. An act with an unseen boss uses its first unseen boss
(Guardian, Hexaghost, Slime Boss; Champ, Bronze Automaton, Collector; Awakened One, Donu and Deca, Time Eater); an act
with all three seen draws its boss natively from all three. The Python `creation` dict is strict
(`{"neow", "seen_bosses", "note"}`), and `boss_history` is rejected on Standard. Invalid input (an unknown or wrong-act boss,
an illegal Note, an ascension above 20) raises `Input` before any Run is built.

The creation profile is configuration and player knowledge, so Standard publishes it in `environment_spec()`, the reset
info (`info["creation"]`) and the record. It is never a per-step observation column. Each reset builds a fresh Run from
the configured creation. Nothing one episode does (bosses becoming seen, the Note) reaches another episode or session.

## Observation

The Standard descriptor (`observation_spec()`) is the only feature schema. Python derives its spaces from it and defines
no features of its own. Groups and columns:

| Group | Rows | Columns |
| --- | --- | --- |
| `context` | 1 | character, ascension, act, floor, room_kind, event_kind, terminal_kind, reward_total, ruby, sapphire, emerald, map_boss, winged_moves, combats_entered, combats_settled, last_encounter, last_outcome, content_profile |
| `player` | 1 | hp, max_hp, gold, block, energy, max_energy, turn, draw_count, stance, focus, hp_before_healing, hp_after_cleanup, mantra_gained |
| `map_nodes` / `map_edges` / `current_node` | 107 / 742 / 1 | floor, x, y, kind, resolved_room, burning, visited, revealed / source_row, target_row / row |
| `permanent_cards` | 1024 | card_kind, upgrades, misc |
| `combat_cards` | 1024 | zone, zone_position, card_kind, upgrades, effective_cost, permanent_row, stasis_enemy_row, selected, base_damage, base_block, magic_number, damage_bonus, cost_kind, free_play, exhaust_on_finish, ethereal, innate, temporary_cost, misc, combat_cost, turn_cost, self_retain, retain, autoplay_free, free_play_once, rolled_cost, modified_combat_cost, hp_loss_discount, cost_zero_this_turn |
| `enemies` | 12 | enemy_kind, hp, max_hp, block, intent_kind, intent_damage, replaced, escaped, half_dead, logical_slot, side, intent_hits, intent_category |
| `powers` | 2048 | owner_kind, owner_row, power_kind, amount |
| `relics` / `potions` / `orbs` | 256 / 16 / 10 | relic_kind, visible_counter / potion_kind / kind, dark_damage |
| `offers` | 512 | choice_kind, status, price, amount, card_kind, upgrades, relic_kind, potion_kind, card_type, permanent_row, owner_wins, neow_category, neow_reward, neow_drawback, required_count, selected_count, event_stage, event_option, param0, param1, param2 |
| `selection` / `selection_counts` | 1024 / 1 | source_group, source_row, eligible, selected, reveal_position, selected_ordinal / required, selected_count, minimum, maximum, confirm_available, operation |
| `actions` | 2048 | verb, source_group, source_row, target_group, target_row, choice_kind, scalar0, scalar1, stance_choice_ref |
| `combat_state` | 1 | facing, surrounded, heart_damage_remaining, heart_cap, previous_card_type, phase, selection_resume_phase |
| `known_draw` / `stance_choices` / `combat_card_offers` | 1024 / 2 / 512 | from_top, offset, combat_card_row / stance / card_kind_or_wish_choice, offer_index |
| `room_params` | 1 | stage0, stage1, stage2, stage3 |
| `action_mask` | 2048 | 1 for each legal candidate |

Each group has a `_known` mask and, for row groups, an `_occupied` mask. Padding is value 0 / known 0 / occupied 0. An
unknown reference inside an occupied row is −1 with known 0. Arrays are owned, C-contiguous, native-endian and row-major.
The descriptor's `semantics` section states the meaning of each rule below and is part of the fingerprint.

- **Vocabularies.** The open families (cards, relics, potions, events, encounters, actors, rooms, choice kinds, selection
  operations, intent categories) come from the checked-in manifest `crates/spire-env/src/standard_vocab_v1.json`. It was seeded
  once in lexicographic order and is append-only: an index never moves when an id is added. Powers use the shared
  `PUBLIC_POWERS` order. Intents use the shared `PUBLIC_INTENTS` order followed by `EVENT_INTENTS`. A shared id added later is
  appended after them, so Standard indices stay fixed (see [observation vocabulary](observation-vocabulary.md)).
- **Enemies.** Only present actors are published (active with HP above 0, or half-dead), in engine order. `logical_slot`
  tracks position. `intent_category` is the source intent class per (monster, move). `intent_hits` is the move's planned
  damage applications, including AI memory such as Book of Stabbing. Both are read from the engine when the move is
  selected; they are unknown for non-attacks (hits) and while intents are hidden (Runic Dome). A Stasis card whose holder
  has retired keeps zone Stasis with `stasis_enemy_row` unknown.
- **Draw pile (M34s-a).** Every draw-pile card that is not published as `known_draw` (or as another row, such as a Seek
  candidate) is a `combat_cards` row in zone `draw` with `zone_position` −1 (known 0). These rows come after every other
  row, sorted by the canonical card key: the published row without zone and zone_position, `permanent_row` last. Rows that
  tie are interchangeable for every card field the M34s-a census classified (published, non-distinguishing, or equal by
  invariant; the list is in the [M34s profile](milestones/m34s-search-scenario.md)), so their order carries no
  information; it is never the physical draw order. With Frozen Eye the order is public and the rows are `known_draw` references in order.
- **Card lifecycle (M34s-a).** The last six `combat_cards` columns are facts the player sees or derives from public history,
  each read by later play: `autoplay_free` (the card still holds an autoplay waiver; displayed cost 0), `free_play_once`
  (a one-use waiver from Forethought or Setup; displayed cost 0), `rolled_cost` (the cost Confusion or Snecko Oil rolled,
  shown when drawn; unknown when none), `modified_combat_cost` (a cost changed for this combat, e.g. Madness,
  Enlightenment, Force Field; unknown when none), `hp_loss_discount` (Blood for Blood's discount from HP lost this
  combat) and `cost_zero_this_turn` (Infernal Blade's cost 0 until the end of the turn). Descriptor semantics
  `card_lifecycle`.
- **Intent damage.** `intent_damage` is the damage per hit as the original `AbstractMonster.calculateDamage` displays it:
  attacker and defender modifiers and stance, Back Attack's ×1.5 truncated on the unfloored value, then the player's
  Intangible cap (1), then the floor. Damage dealt is unchanged (Back Attack truncates after the floor at the hit, as the
  original's `applyPowers`); only the display moved to the original's order (M34s-a).
- **Heart cap.** `combat_state.heart_cap` is the present Corrupt Heart's live Invincible cap (300 at A0–A18, 200 from A19).
- **Relic counters.** In Standard Run observations (dense and compact) and Standard combat views (dense and compact),
  `relics.visible_counter` is known (`known = 1`) whenever owned for the 18 persistent relics matching the
  [combat entry resource descriptor](combat-entry-resources.md) `relic_counters` convention (all other relics keep
  `0 / known = 0`). This publication contract is documented here rather than in descriptor `semantics` so the `v1`
  observation and combat-view fingerprints remain unchanged:
  - **Numeric counters (14):** `neows_lament` (`1..=3` active, `-2` used), `inserter` (`-1..=1`, normally `0..=1`),
    `pen_nib` (`0..=9`), `nunchaku` (`0..=9`), `ink_bottle` (`0..=9`), `happy_flower` (`0..=2`), `incense_burner` (`0..=5`),
    `sundial` (`0..=2`), `girya` (`0..=3`), `tiny_chest` (`0..=3`), `omamori` (`0..=2`), `matryoshka` (`0..=2`; `0` spent),
    `wing_boots` (`0..=3`; `0` spent) and `circlet` (`1..=i32::MAX`). Newly equipped relics or omitted optional catalog keys
    default to `0` (`1` for `circlet`).
  - **One-shot / armed state flags (4):** `lizard_tail` (`0` unused, `1` used), `maw_bank` (`0` active, `1` used),
    `nloths_hungry_face` (`0` unused, `1` used) and `ancient_tea_set` (`0` unarmed, `1` armed after entering a campfire).
  - **Not published (`known = 0`):**
    - `du_vu_doll` — derived directly from the Curse count in `permanent_cards`, not a stateful counter in `relic_counters`.
    - Combat-only numeric counters (`kunai`, `shuriken`, `ornamental_fan`, `letter_opener`, `velvet_choker`, `pocketwatch`,
      `horn_cleat`, `captains_wheel`, `stone_calendar`) — reset on victory and not part of `combat_entry_resources`.
    - Combat-only greyed-after-trigger relics (`anchor`, `centennial_puzzle`, `fossilized_helix`) — combat-local visual state
      with no numeric counter or `combat_entry_resources` entry.
    - Internal engine flags not shown as a counter or used/greyed state in the original game (`orange_pellets`, `art_of_war`,
      `necronomicon`, `strange_spoon`, `red_skull`, `self_forming_clay`, `ceramic_fish`, `red_circlet` and similar latches).
- **Act 1 map at Neow.** In Standard Run observations (dense and compact), the Act 1 map is created at run start before
  Neow, as in the original game. At floor 0 (`room_kind = neow`) and on every Neow follow-up screen before the first map
  move (card reward, potion reward, Neow deck selection, and relic obtain follow-ups), `context.map_boss` (`known = 1`),
  `context.winged_moves` (`0 / known = 1`), `map_nodes`, and `map_edges` publish the full Act 1 map, while `current_node`
  stays `-1 / known = 0` until the first map move.
- **Event and room values.** Event rows carry `event_stage`, `event_option` and up to three displayed numbers
  (`param0..2`). `room_params` carries up to four stage numbers (Treasure `stage0` is the chest size). Their meanings per
  (event, stage, option, index) are the descriptor's `param_semantics`. Fixed identities and numbers of the six
  accepted-handler events are in `event_constants`.
- **Capacities.** The preset `standard-default-v1` covers every structural engine bound (deck ≤ 999, selection ≤ 1,000, map
  105 + boss + the A20 second-boss node, present enemies ≤ 9). `offers` needs at most 20 rows: the Library's card board
  is the largest screen, and a shop has at most 15 rows (13 item slots, purge and leave). With The Courier a bought card,
  relic or potion is restocked in its own row, as in the original, so a shop never grows. Custom capacities may be larger.
  Exceeding a capacity is a typed `Capacity` fault, never a loss or a truncated row list.

## Actions

The action space is `Discrete(2048)` with the `action_mask`. An index is the core candidate index of the current boundary,
and each legal candidate has one row in `actions`. Indices are not stable game identities; always step with the current
mask and token. Every Standard candidate kind is encodable: full and short Neow, map moves (including Winged Boots), combat
plays, potions (`use_potion`, `discard_potion`), card offers, rewards (including Singing Bowl), shop (including purge), campfire
Rest/Smith/Recall/Lift/Toke/Dig, every event row, treasure, boss relics, Act 3 end, the A20 second boss, Act 4, the Heart and
TrueVictory. No choice kind is encoded as padding. A nonterminal boundary always has at least one legal action.

## Steps, rewards and terminals

`step(token, index)` returns the next boundary, `reward`, `terminated`, `truncated` (always false) and `reward_events`.
`reward_events` itemises the reward and sums to it:

| Item | Amount |
| --- | --- |
| `NewFloor{act, floor}`: first entry to a floor of Acts 1–3 (including the A20 floor 51) | +1 |
| `NewAct4Floor{floor}` | +10 |
| `FirstKey(key)`: first Ruby, Sapphire or Emerald key | +5 |
| `HeartVictory` | +100 |
| `Death`, `EmptyDeck` | −1 |

Revisits, repeated keys, reads, resets, invalid input, faults and `Act3NoKeys` add nothing. Python step info carries
`reward_events`, `episode_return` and `heart_victory`. The terminal reasons are `heart_victory`, `death`, `empty_deck` and
`act3_no_keys`; any of them sets `terminated`. A combat `Escaped` outcome continues the Run. TrueVictory is the final view
after the HeartVictory terminal.

## Errors and faults

Invalid input (`Input`), a stale token (`StaleToken`), a step before reset (`NotReset`), a step at a terminal (`Terminal`) and
a closed session (`Closed`) change nothing. An operational problem (a core fault, `Capacity`, a delivery fault) freezes the
session: the error is retained, the record notes whether the step committed and was recorded, no reward is added and no
terminal is set. Nothing is retried. A frozen session cannot step, reset or restore. Python maps these errors to
`RunInputError`, `RunStateError`, `RunFaultError` and `RunUnsupportedBoundaryError`.

M38e: `fault_cause()` returns the cause a session froze with, whether or not it records: for a step whose post-step encode
failed, the `Capacity` fault behind the returned `DeliveryFault("post-step Run encoding failed")`. It is `None` while the
session is healthy, and a forked or fresh session has none. Rust `RunSession::fault_cause()` returns the full
`RunSessionError` (privileged). Python `NativeRunSession.fault_cause()`, `NativeRunBatch.fault_cause(slot)`,
`RunEnv.fault_cause()` and `RunVectorEnv.fault_cause(slot)` return `None` or `{"kind", "message", "capacity"}` in the
record-error shape; a core cause keeps the redacted message `native Run fault; inspect privileged reproduction`.

## Seeding

`reset(seed)` starts ordinal 0 of `seed`. `reset(None)` continues the same seed at ordinal + 1 (the first `reset(None)` uses
seed 0). Run randomness is HMAC-derived per (partition, ordinal, scope), and combat streams per (ordinal, act, encounter,
visit). Reads (`decision`, specs, `record`, `reproduction`, `exact_checkpoint`) never draw. The spec, info and descriptor
carry no seed, RNG state or cursor.

## Records and semantic replay

With `record_replay=True`, `record()` returns an owned `RunEpisodeRecord`. It holds the identities, config (including
creation), seed, ordinal, the accepted actions with their rewards and terminals, and any fault. `to_json`/`from_json` is the
portable form (exact shape; unknown keys are rejected). `replay_run(&record, capacities)` (Python
`NativeRunSession.replay(bytes)`) re-runs the actions from the record's start. It checks the identities, the fingerprint, that
each action was offered, each reward and terminal, the reward items and the recorded fault. Replay checks gameplay, not
every configuration value. A field that changes neither legality nor rewards is not bound by replay, and records are not
signed.

**Re-recording (M34s-a, design §4.12).** The draw rows and card lifecycle columns change the Standard observation
fingerprint (`efbc1253…` → `bf8e1d11…`). A Standard record made between M34b (`d1825a96`) and the M34s-a merge carries
the old rules id (`spire-gym-native-standard-rules-v1`, checked first) and the old fingerprint, so `replay_run`, `RunSession::from_record` and Python `NativeRunSession.replay` reject it with a typed
`IncompatibleReplay` (Python `RunInputError`), never a silent mismatch. There is no legacy-fingerprint replay path:
re-record Standard runs from that window. Records of the captured profiles are unaffected by the fingerprint change (their
fingerprints and rules ids do not change), but the gameplay fix G-a4 (see the observation-vocabulary CHANGES) can make a
rare retained M10, M25 or Gym66 record diverge: one that reaches a card played by Havoc (or Omniscience) and later
returned by Exhume (or Tantrum) and played again now costs energy, so replay stops with a typed `IncompatibleReplay` at
that step, never silently. The retained frozen-replay inputs (323) are unaffected.

### Replay to a chosen decision

`RunSession::from_record(&record, steps, capacities)` (Python `NativeRunSession.from_record(bytes, steps)`,
`RunEnv.from_record(bytes, steps)`) returns a live session at decision `steps`, after the record's first `steps` actions. It
validates the record as replay does, starts at the record's seed and ordinal under its config with `capacities`, and drives
each recorded action through the session's own `step`. The live publication, capacity, reward and fault checks therefore
apply unchanged.
- `steps` past the end raises `Input`.
- A prefix that diverges raises `IncompatibleReplay`.
- A prefix that reaches a recorded fault that recurs (a core, capacity or reward-item fault) reproduces it and returns that
  error.
- A recorded fault that cannot recur (a transport or batch delivery fault, or a capacity fault under larger capacities) does
  not stop the prefix, as in replay.

The new session's record is the prefix and continues from it. `reset(None)` then continues at the record's ordinal + 1. The
cost is about 150–180 µs per accepted step (release build, A0 rollouts), against about 80–105 µs per step for `replay_run`.

## Exact checkpoints (privileged)

> **Oracle warning.** An exact checkpoint copies the whole hidden state: the deck order, RNG counters, future card rewards
> and enemy AI. Restoring it replays the same hidden future, so "step, look, restore" reveals information the player does
> not have. Use exact checkpoints for exact-world reproduction: paired or repeated starts, debugging, tests. Do not use them
> as planning input. Public-information branching is a separate M34s feature.

- `exact_checkpoint() -> ExactCheckpoint` works on any reset, unfrozen, unclosed session, terminal included. Taking a
  checkpoint changes nothing.
- `exact_restore(&checkpoint) -> RunBoundary` needs the same profile and config (capacities, creation, recording). It
  abandons the current episode, restores seed, ordinal, record prefix and last step, and republishes the boundary under a new
  serial, so every earlier token is stale. A later `reset(None)` continues at the checkpoint's ordinal + 1. A frozen or closed
  session cannot restore, and a rejected restore changes nothing.
- `RunSession::exact_fork(&checkpoint) -> RunSession` creates a new session with a new identity and its own tokens and
  record. It works even after the source session has frozen or closed: the fork does not inherit a later fault. That is an
  explicit caller choice, not a retry.

`ExactCheckpoint` is opaque and immutable. It has no accessor, no `Clone`, `PartialEq` or `Hash` (state equality would be a
hidden-state side channel), and its `Debug` output is `ExactCheckpoint { .. }`. In Python it cannot be pickled or copied
(`TypeError`), its repr is redacted, and equality and hashing are by identity. A checkpoint can be restored or forked any number
of times. It is in memory only; the record is the portable form. At the first Act 3 boss, a checkpoint holds about 0.85 MB
and takes about 30 µs to take or fork (release build).

On the Gymnasium facade, `exact_checkpoint`, `exact_restore`, `exact_fork` and `from_record` are methods of the base `RunEnv`
(reach them through `env.unwrapped`), not part of the Gym API. `RunEnv.decision()` returns the current `(obs, info)` of a
forked or replayed env.

**`Run::decision()` and `PublicDecision` (privileged Rust core).** The core's typed decision is a privileged Rust-core
surface, like the `exact_*` tools and records, and lies outside the public information set (M34s-b final review v2, PM
ruling). It names cards by their native instance handles, which its actions also carry (`PlayCard { instance }`,
`SelectCard { instance }`), so it shows which of several identical combat-local copies is which. The public surfaces
encode it into the Standard combat view, whose arrays and info carry no instance handle (see "Information set" under
public belief and search). No binding exposes it: no Python observation, info, error, repr, spec, root, digest or sample
carries it. The search arena redacts core errors (`BRANCH_CORE_FAULT`). A live session's Rust `RunSessionError::Core`
fault keeps its core fault, including the attempted action, as a privileged fault diagnostic like the reproduction;
Python reports it only as "native Run fault; inspect privileged reproduction". Do not feed `PublicDecision` to a policy or
a planner that must act on public information.

## Standard combat view and sessions

**Combat view.** `combat_observation_spec()` and `combat_view()` on a Standard session return the Standard combat view
`spire-gym-standard-combat-view-v1` (fingerprint domain `spire-gym/combat-view/standard/v1\0`). It is a projection of the
Standard observation: groups `combat_context`, `player`, `permanent_cards`, `combat_cards`, `enemies`, `powers`, `relics`,
`potions`, `orbs`, `selection`, `selection_counts`, `actions`, `combat_state`, `known_draw`, `stance_choices`,
`combat_card_offers` and `action_mask`, with Standard's columns, vocabularies, domains and capacities (each group equals the
Standard observation's at the same boundary). `combat_context` holds the Standard `context` columns character, ascension,
act and room_kind, plus `encounter` (the live combat's encounter, in the Standard encounter vocabulary) and `burning` (1 for
a burning elite); both are unknown outside a live combat. `actions` rows are the Run's native dispatch indices: step the Run
with the sidecar's token and row. Outside combat the mask is empty and `info.routing` is `noncombat`. The info carries
`combat_view_id`, `active`, `routing` (`combat`, `combat_selection`, `noncombat`), `selection_owner`, the phase, the visit,
entered/settled counts and a sticky `last_exit`; it is not a feature. The captured, policy-v3 and Gym66 view descriptors and fingerprints are unchanged; their
values change only as listed in the [observation vocabulary CHANGES](observation-vocabulary.md) (the Back Attack display
wherever Shield and Spear is admitted, including Gym66 `ironclad-combat-v1/v2`, and the G-a4 gameplay fix).

**Sessions (`standard-combat-v1`).** `CombatTrainingCatalog::standard_from_json` and `CombatTrainingSession::new_standard`
(Python `NativeStandardCombatSession` and the Gymnasium `StandardCombatEnv`) start one Standard combat per episode from
owned resources.

Read the [combat entry resource descriptor](combat-entry-resources.md) before
constructing a catalog to get per-character relic and potion IDs, counter and
companion rules, potion slots and entry bounds.

- **Catalog** `{"catalog_schema_id": "spire-gym-standard-combat-catalog-v1", "profile_id": "standard-combat-v1", "entries": [...]}`,
  ≤ 1 MiB, 1–256 entries, unknown fields rejected (hidden state such as `draw_order`, `seed`, `rng` or `hand` is never an
  input; M34s-c adds `bottled_cards`, `position` and recipe entries, [below](#tactical-starts-m34s-c)). Each entry: `id`, `character`, `ascension` (0–20), `encounter` (any row
  of the Standard setup table; its act is the setup act), optional `burning` (`strength`, `max_hp`, `metallicize` or
  `regeneration`; elite encounters only), `hp`, `max_hp` (≤ 999), `gold`, `deck` (1–999 `{card, upgrades, misc}`, with
  entry-generated cards such as Mark of Pain's Wounds counted toward the engine's 999-card bound: opening generation
  up to the first published decision, while later play issues up to 32,767 identities; an unordered multiset;
  only values the engine runs: Searing Blow up to 73 upgrades, `misc` 0 except Genetic Algorithm 1–999 and Ritual Dagger
  15–3003), `relics` (the
  character's complete relic union, in acquisition order), `relic_counters` and `potions` (the slot count is 3, or 2 from
  A11, plus 2 with Potion Belt. Entries without the Belt also accept the two retained extra slots).
  The entry starts with these resources already owned, so acquisition effects do not repeat. The normalised
  catalog is fingerprinted (`spire-gym/standard-combat-catalog/v1\0`) and returned by `catalog_descriptor()`.
- **Episode.** `reset(seed, entry_id)` builds the Run from the validated resources and enters through the shared
  `enter_owned`; steps use the shared resolver. The episode ends at the combat's own terminal, before Run settlement:
  combat-end hooks (Burning Blood, Black Blood, Repair) have applied, on a Smoke Bomb escape too; settlement effects (Meat on the Bone, Face of Cleric)
  and rewards never apply. `info.terminal_reason` is `victory` (an all-enemies-escaped victory sets
  `info.all_enemies_escaped`), `death` or `escaped` (Smoke Bomb), with `hp_before_healing` and `hp_after_cleanup`. The
  reward is +1, −1 or 0; `truncated` is always false. Faults freeze the session and are never retried.
- **Observation** is the Standard combat view; `info` adds `start_kind` (`fresh_start`, `synthetic_position` or
  `reachable_recipe`; also in each catalog descriptor entry), `entry_id` and `episode_ordinal`.
  No seed or hidden value appears in observations, info or specs; the effective seed is only in `diagnostic()`, an explicit
  oracle (a twin session with that seed replays the true future).
- The Ironclad Gym66 surfaces reject `standard-combat-v1` catalogs (and `new_standard` rejects Gym66 catalogs) with
  `UnsupportedBoundary` (Python `RunUnsupportedBoundaryError`).

### Compact Standard combat view (M39b)

Set `observation="compact"` on `NativeStandardCombatSession`,
`StandardCombatEnv`, `NativeCombatTrainingBatch(kind="standard")`, or
`StandardCombatVectorEnv`. Supported Python `public_search(...)` factories
take the same keywords, including searches rooted at a Standard `RunEnv` and
nested searches rooted at a `PublicBranch`. Each arena selects its own branch
layout and exposes it through `observation_spec()`. A fork inherits its arena's
layout. Root digest, sample keys and action indices are independent of layout.

| Preset | Array bytes per slot | Fingerprint at preset widths |
| --- | ---: | --- |
| Dense (default layout) | 644,378 | `5d8147e13ded030c7faa501a8202eb2588915c2e1330b30cac5b06afc9f9916e` |
| `standard-combat-compact-v1` (default compact preset) | 229,926 | `49cd162afb9710bc6a27ed78eb6ef6dd84af83ae20317e0fffb106b5963ec3e8` |
| `standard-combat-compact-play-v1` | 143,313 | `fbfade07003bd64ad6071243ec3a52e23413c88c5758ca702a515945935439ae` |

The compact schema uses the fingerprint domain
`spire-gym/combat-view/standard/compact/v1\0`. Widen each value array to the
dense dtype and zero-pad row axes to recover the dense observation. Columns,
vocabularies, row order, known and occupied flags, and legal action indices
have their dense meanings. Optional `capacities` override
`permanent_cards`, `combat_cards`, `enemies`, `powers`, `relics`, `potions`,
`orbs`, `offers`, `selection` and `actions`, each from 1 through its dense
width. `combat_cards` also sizes `known_draw`; `offers` sizes
`combat_card_offers`. Pass `capacity_preset` and `capacities` with compact
selection. Legacy combat selectors and the Run combat projection reject
compact selection with `RunInputError`.

In Rust, construct a `StandardCombatSessionConfig::compact(preset)` with
`StandardCombatCapacityPreset::Bounds` or `Play`, then pass it to
`CombatTrainingSession::new_standard_with_config`,
`CombatTrainingBatch::new_standard_with_config`, or
`PublicSearch::new_with_combat_layout`.

When a row count or value cannot fit, the writer returns a typed `Capacity`
fault. The cause names the group or column and the required and available
counts or values. Scalar reset exposes the capacity error. A committed
standalone step that cannot publish returns a delivery fault, freezes the
session and retains the original cause for `fault_cause()`. A wider row
override can resolve a row fault. Value widths follow the selected schema.
Existing reachable recipes accept Standard Run records as before. Standalone
Standard combat has no episode recorder or exact checkpoint API.

**Public knowledge (core).** `Combat::draw_knowledge()` is the exact posterior over the draw pile's card-class sequence
given public history (`spire-gym-public-knowledge-v1`, design §4.5.1), or `Unrepresentable` until the next shuffle when an
operation leaves the exact model. `Combat::preroll_sets()` holds the values of hidden pre-rolled move numbers (Louse Bite,
Darkling Nip) consistent with every published intent display and execution. Neither is read by rules or published in an
observation; the M34s belief model (part b) consumes them.

**Measured costs (M34s-a; release build, ignored measurement tests, not gates).** On the supplied Standard routes (4
characters × {A0, A20}; the environment routes reach the Heart; in the core knowledge measurement both Watcher routes stop
at the 4,000-step cap), a Standard encode at a combat boundary took a median of about 22–25 µs without draw rows and 23–28 µs with
them (2–10 draw rows; `spire-env` `tests::m34s_measure`). `Combat::draw_knowledge()` took a median of 6–21 µs per combat
decision (p99 under 36 µs); every route stayed at one component and never became `Unrepresentable`
(`spire-core` `run::tests::m34s_measure`, `--features m34-diagnostics`). The bound is 65,536 components. Knowledge
maintenance (every draw-pile operation and pre-roll observation) and the core draw multiset run only in a combat entered
with public knowledge (the Standard Run and `standard-combat-v1`; `Combat::maintains_public_knowledge`): there it costs
8–19 µs per core step on supplied Standard A20 routes (14–28%). Other profiles do none of it; their core step time equals
base (Gym66-style Ironclad 13.6 vs 13.5 µs, M10 12.0/10.9 vs 11.8/10.7 µs; `m34s_knowledge_maintenance_cost_per_step`).

## Public belief and search (M34s-b)

Ids: belief `spire-gym-public-belief-v1`, knowledge `spire-gym-public-knowledge-v1`, search `spire-gym-public-search-v1`.
The observation of every branch is the Standard combat view above. Nothing here changes a gameplay rule, a descriptor or a
fingerprint.

**Roots.** `RunSession::public_root()` (Standard profile, at a combat decision) and `CombatTrainingSession::public_root()`
(`standard-combat-v1`) return an opaque `PublicRoot`: a combat-scope Run copied by one positive-list constructor
(`Run::combat_scope`: character, ascension, act, floor, room label, HP, gold, deck and permanent identity counter, keys,
combat progress and identity, item custody) plus the live combat, canonicalised. Canonical means the unknown draw cards are in
canonical (class, handle) order, every combat stream (shuffle, card random, each actor's AI stream) is re-derived from a fixed
zero Run root at the public identity (act, encounter, visit, actor slot, actor handle) with cursors at zero, and each
pre-rolled value with several consistent candidates sits at its smallest candidate. Run-level hidden state (map unknowns,
pools, events, bosses, the Run RNG) is absent by construction. Public-equivalent worlds give equal roots. `digest()` is
SHA-256 over the root's encoded Standard combat view and its public knowledge in normal form.

A root fails closed with `UnsupportedBoundary` naming a class of reason, never a value: not in combat, terminal, faulted,
closed or not reset; a captured, policy-v3 or Gym66 surface; draw knowledge beyond the exact model (L1); a pre-roll without a
consistent set; a Runic Dome state outside the hidden-move model (L2, below: "hidden intents are not modelled", "a card read a
hidden intent", "an executed enemy move was not identifiable", "a hidden pre-rolled value was shown by damage", "a redrawn
hidden-move world is not a valid combat state"); or a
continuation outside the allow-list. The allow-list is one exhaustive
match, nested kinds included, with no wildcard arm. It denies a randomly chosen autoplay target held across a suspended child
play (Havoc, Mayhem, Distilled Chaos playing Secret Technique or Secret Weapon), a Flask of Poison bounce's chosen target, a
Defect Chaos holding sampled orb rolls, every nested child play or queued repeat that holds an enemy target not recorded as
the player's own choice (M40a: a repeat of a hand play, from Double Tap, Duplication, Burst, Amplify, Echo Form or Necronomicon,
copies the target the player chose and is a public root; a randomly drawn target, from Havoc, Mayhem, Distilled Chaos or
Omniscience, and any repeat of such a play stay denied), captured but unoffered generated cards, an Alchemize
proposal, enemy spawn or replacement work in progress, and a thief's rolled branch before its move roll.

**What a branch re-samples.** Sample `k` of a root uses `key = HMAC-SHA256(research_root, "spire-lab-research-rng-v1\0belief-v1\0sample\0" ‖ digest ‖ k_be)`,
where `research_root` is the caller's `research_seed` under the `spire-gym-run-u64-le-v1` adapter. R1: the draw pile's class
sequence is drawn from the exact draw knowledge (a component with probability proportional to its weight, then each bag's first
card uniformly over its copies that are not top-excluded and the rest in uniform order). Published known cards keep their
positions; for each class, that class's remaining handles in canonical order fill its sampled positions top to bottom (the
labels of identical copies are not resampled; see "Identical copies" below). R2: the
branch's Run root and every combat stream are derived from the key through the gameplay derivation. R3: each ambiguous
pre-roll is drawn uniformly from its consistent set. R4 (Runic Dome only, M40c): each enemy's hidden move is redrawn by
replaying its public roll record (L2) through the gameplay move selection with the branch's own stream; for Writhing Mass the
whole chain of Reactive re-rolls is replayed. Everything else is kept. `(root, research_seed, k)` fixes the world: equal
roots with equal `(research_seed, k)` give equal worlds (common random numbers). Different roots, including a root taken
again from a branch, have different digests and so independent streams. The research label lies inside the reserved domain,
so a research seed equal to a gameplay seed still draws independently.

**Search arena.** `PublicSearch::new(root, SearchConfig{research_seed, limits})` owns its root and every branch. It holds no
reference to the live session, which may step, reset, restore or close freely.

Compact branch admission validates the sampled world's first full view before
issuing an ID or consuming a sample or budget. Full and Mask step preflight
check that the legal table fits the published action width. Either mode
commits and freezes just that branch if the successor action table overflows.
Full also checks the other groups and values. Mask can continue through a
non-action overflow using the returned token and mask, including from a live
fork. A full `decision()` can then raise `Capacity` without changing the
branch. A faulted branch's diagnostic view replays its accepted prefix.
After a committed encode fault, replay can repeat the same `Capacity`;
`actions()` remains readable and diagnostic reads spend no budget.

The compact arena's retained-memory estimate uses 832 KiB of non-knowledge
heap per root Run and per live branch Run. The highest sampled Run retained
408,113 bytes excluding public knowledge, measured across a 999-card start,
sampled branches, forks, a high-generation rollout, and states past 999 card
identities (1,024 published rows, a Mask branch extended past a full-view
`combat_cards` overflow, retained purged copies). Larger states, which Mask
branches can reach, are outside the measured envelope. The estimate covers
that measured envelope plus structural arena accounting. Caller-owned
outputs, Python wrappers and transient worker or encoder memory are outside
the retained estimate. The dense arena's fixed accounting includes the new
optional layout pointer.

| Operation | Effect |
| --- | --- |
| `branch(k)` | A new branch at sample `k` (`None`: the smallest index this search has not used). A repeated `k` gives an identical world |
| `decision(b)` | The branch's current Standard combat view, token and info (encoded on demand, owned) |
| `step(b, token, index, Full or Mask)` | One action through the shared resolver; returns the full view or only its legal mask, the reward (victory +1, death −1, escape 0, at the combat's own terminal), `terminated`, `truncated` and info. A pick among identical draw-pile copies applies the label-free rule where exact and refuses the rest (below) |
| `fork(b)` | An exact copy of a live branch in its sampled world, with a new id and tokens; it inherits the step count |
| `actions(b)` | The branch's accepted action indices since its root |
| `close(b)` | Frees the slot; later use of `b` is `Closed` |
| `public_root(b)` | A new root from a live branch (re-determinisation); a nested search has its own limits and counters |
| `counters()`, `spec()` | Live, created and closed branches and total steps; the ids, limits, hard caps, `max_retained_bytes` with its per-branch parts (`branch_retained_bytes`), the root digest and the view fingerprint |

Branch ids come from the shared session allocator, so a branch token never equals a session token. A branch's first boundary
has the root's view and action rows, so root action index `i` is branch action index `i`. Stale, foreign and closed tokens are
rejected with no effect. Limits are `max_live_branches`, `max_branches`, `max_steps_per_branch` (counted from the root, so a
fork inherits its parent's count) and `max_total_steps`, each validated against the hard caps 4,096 / 1,048,576 / 100,000 /
100,000,000. Creating past a branch limit, or stepping past the total, is a typed `Budget` error (Python `RunBudgetError`)
with no effect. Reaching `max_steps_per_branch` ends the branch with `truncated=true` and end reason `step_limit`. A step
fault freezes only its branch. The faulting step returns the class-only `SearchCoreFault(class)` with the message
`BRANCH_CORE_FAULT` (Python `RunFaultError`): the arena redacts every core error from a root or a branch, because a core
fault carries the attempted action and its card instance. Only the error's closed class survives (spire-3zm, additive):
`kind`, one of `CORE_FAULT_KINDS` (`invalid_ascension`, `invalid_action`, `unsupported`, `registry`, `terminal`,
`bound`, `run_unsupported_boundary`, `run_invariant`, `combat_unsupported`, `combat_invariant`, `combat_effect_guard`,
`combat_rng_exhausted`, or `panic` for a contained panic), one kind per `RunError`, `RunFaultKind` and combat
`FaultKind` variant (the three engine-bound variants share `bound`, which search reports as `EngineBound` instead),
and `checkpoint`, the static code-site name a retained fault records (for example `combat.runtime`; `None` otherwise). Neither carries a payload, message, action or handle. Python reports it as the
`fault_class` dictionary (`{"kind": ..., "checkpoint": ...}`) on the scalar `RunFaultError` and on the per-entry fault
dicts of `step_many` and `playout_many`, next to `bound` for engine bounds; the message and the existing keys are
unchanged. Later `step`, `fork` and `public_root` return `BranchFaulted` (Python `RunStateError`), the
accepted prefix (`actions`) and the last boundary stay readable, and nothing is retried or revived. A terminal or truncated
branch cannot be forked. A step error after the engine committed (a publication or capacity error) faults the branch the
same way. There is no native wall-clock limit; every call is bounded and consumers enforce deadlines between
calls. Branches never retain encoded views, and `Mask` steps skip encoding for rollouts.

**Information set.** The privacy contract is stated over the encoded surfaces: the Standard combat view arrays and their
sidecar info (design §4.10 P1), the search's specs, counters and errors, and the roots, digests, samples and branches
built on them. Records and reproductions are privileged (they carry the seed). The core typed `Run::decision()`
(`PublicDecision`) is not one of them either: it is a privileged Rust-core surface (see "Exact checkpoints (privileged)"). It names cards by their native instance
handles, which actions also carry (`PlayCard { instance }`), so its information set includes which copy is which. Two
worlds that differ only by an exchange of identical copies' labels are distinct there by construction (final review v2
finding 1). A consumer that needs the belief's information set must read the encoded view, not `PublicDecision`.

**Identical copies (final review I1).** Combat-local copies of one card class are interchangeable in every encoded output,
and once they have been shuffled together which copy is which is hidden. The order-hiding grids (Seek, Omniscience, Secret
Technique, Secret Weapon) therefore forget the published draw positions of any class with two or more copies among their
candidates when they open, order the combat-local copies of one card id by class before instance, and the draw knowledge
reads only public facts for a grid pick (a published copy plus another copy of its class is `Unrepresentable` until the next
shuffle; this also applies when Seek takes the whole draw pile without opening a grid, a fail-closed over-denial).
A hidden pick (recheck R1) follows the same principle. Bronze Orb's Stasis and Violence take a draw-pile card uniformly
at random, which shows its class but never which copy. When the draw pile holds two or more copies of the taken class,
its published draw positions are forgotten first, and the draw knowledge's uniform removal is the exact mixture. Stasis
maps its roll by card id and physical pile position, never by instance rank. No encoded output, root, digest, sample or
branch depends on which identical copy a hidden choice (RNG, handle or rank) took.

A sampled world keeps the true labels of identical copies. Its canonical arrangement fills each class's sampled positions
in handle order, so a grid's handle rule would always remove a given copy (for example the topmost) instead of a copy
drawn from the posterior. A branch therefore applies a label-free rule where it is exact (M40a): in a single-pick draw
grid (Secret Weapon, Secret Technique, Omniscience, Seek) with two or more same-class candidates, none published, the
draw order not revealed (no Frozen Eye) and the draw knowledge exact for the class (every unpublished copy in one bag with
no partial top-exclusion, the condition of the knowledge's own grid removal), the pick removes a copy chosen uniformly at
random by pile position from a research stream keyed on the branch's sample key and its accepted-action count. Naming any
identical candidate gives the same outcome, replay and forks reproduce it, and the choice is independent of labels and of the
game's streams. Every other pick among two or more same-class grid candidates that are not all published (a two-pick Seek+,
Frozen Eye, copies in separate public segments or with partial top-exclusion, a mix of published and unpublished copies)
is refused with no effect and the branch still live: `UnsupportedBoundary` (`HIDDEN_ORDER_PICK`, Python
`RunUnsupportedBoundaryError`); choose another action. The refusal is conservative: the branch's next view would be equal
whichever copy is taken, but its later draws would not follow the posterior. `PublicRoot` equality is the digest and
capacities, the public content: two public-equivalent combats may hold canonical worlds whose copy labels differ, and no
output depends on them.

**Python.** `RunEnv.public_search(research_seed, *, limits=None)` and `StandardCombatEnv.public_search(...)` return a
`PublicSearch`. `limits` is a mapping of any of the four limit names; a missing name, or `limits=None`, takes the hard cap.
The four limits may instead be passed as individual keywords, all four together. A `PublicSearch` has `branch(k=None)`,
`limits()` (the limits in force), `counters()`, `spec()` (the root digest is `spec()["root_digest"]`) and `close()`; a `PublicBranch` has `decision()`, `step(action, view="full"|"mask")`, `fork()`, `actions()`,
`public_search(...)` (a nested root) and `close()`. A new branch or fork starts with token `(branch_id, 0)`, so a Mask
rollout never encodes a full view. Native objects have redacted `repr` and refuse pickling.

**Privacy oracle.** P1: standalone starts from different seeds with byte-identical public histories have equal roots
(81 natural pairs per character in the test scan, each first shown to differ in its true world). P2: a root is unchanged when
the Run RNG, every stream key and cursor, the unknown draw order within the knowledge's support, or an ambiguous pre-roll is
perturbed, at main and selection decisions; a disallowed payload gives `Unsupported`. P3: equal roots give identical branches
step by step. I1: label-swapped twins (two identical combat-local copies exchanged, across draw positions and between hand
and draw) publish identical views, roots, digests and branches at a normal decision and at the grid, in Seek, Secret
Technique and Secret Weapon families, and the review's Scry-then-Seek pair yields the same knowledge (`Unrepresentable`,
true posterior 3/4) in both hidden orders. P4: a branch's keys are the research derivation and differ from the root's and the true world's. P5: the
sampler's exact induced distribution (every path of its uniform draws enumerated) equals the brute-force posterior; pre-rolls
are uniform on their sets. P6: the combat state, enemy memories, card data, knowledge tracker and the continuation allow-list
are classified by exhaustive destructuring, so a new field or variant fails to compile until it is classified. P7: views,
info, specs, counters, errors and `Debug` output carry no seed, key, cursor, pre-roll value, research seed or sample index.
Negative controls fail as they must: leaky canonicalisers (keeping streams, the draw order, an ambiguous pre-roll or a
captured target); a sampler returning the true order, passed through the same P5 comparison at every ambiguous oracle step;
and part a's grid rule (no forgetting, the old order), which shows the hidden copy order.

**Measured costs** (release, ignored test `m34s_search_measure`, medians; 4 characters × {A0, A20} at the first Act 3 boss of
the supplied routes, and standalone starts; measured, not gated): `public_root()` 0.36–0.54 ms; `PublicSearch::new` 1–3 µs;
`branch()` 24–113 µs; `step` Full 62–287 µs and Mask 24–241 µs; `fork` 1.3–2.4 µs.

**Retained bytes** (final review I2). `spec()["max_retained_bytes"]` (`search_retained_bytes_bound`) bounds the whole
arena. It is the sum of three parts, itemised in `spec()["retained_bytes"]`:
- **fixed:** the arena and its root, plus the root nodes of its three collections;
- **`max_live_branches` × the per-live-branch bound** (`branch_retained_bytes_bound`, itemised in
  `spec()["branch_retained_bytes"]`);
- **`max_branches` × a closed-branch entry and a used-sample entry**, since those sets grow with branches created.

A Run is counted as `BRANCH_RUN_BYTES_ESTIMATE` (832 KiB of heap; 64 KiB before spire-k79) plus its draw knowledge, capped at `KNOWLEDGE_BYTES_CAP` =
2 MiB. The cap is enforced: a larger knowledge is `Unrepresentable`, so its root is Unsupported and a branch's knowledge
never exceeds it. A live branch adds:
- its boxed record (the inline Run);
- 16 bytes per step up to `max_steps_per_branch` (8 bytes per accepted action, doubled for vector growth);
- the legal-action table (`caps.actions` actions);
- its slot in the branch map.

Collection entries use a B-tree bound (a non-root node holds at least 5 of its 11 slots). Every term except the Run
estimate follows from the data structures. The Run estimate rests on allocator measurement: the test binary's counting
allocator measured at most 12,889 bytes for a root's heap, draw knowledge included, at the first Act 3 boss of the
supplied routes (4 characters × {A0, A20}). Past the old 999-identity cap it measured 390,366 bytes of non-knowledge
heap at a 999-card root and at most 408,113 bytes across 1,024 published rows, a Mask branch extended past a full-view
`combat_cards` overflow (1,039 cards) and retained purged copies; the estimate is twice that peak, rounded up to 64 KiB,
the same as compact search's. Larger states, which Mask branches can reach, are outside the measured envelope. The
gated test `k79_search_heap_past_999_identities` checks those states and both estimates. The gated test `arena_heap_stays_within_the_published_bound`
checks real allocations against the bound after rollouts, forks and closes. It covers 16 standalone roots (4 characters ×
{A0, A20} × 2 encounters); typical arena use is under a tenth of the bound.

**Per-step cost on other profiles.** Part b adds
no per-step cost on other profiles: the shared Python observation helper is byte-identical to base, and the release mean
core step on Gym66 v2 was 13.6 µs (base 14.6 µs) and on the M10 Run 11.5 and 10.7 µs (base 12.7 and 11.1 µs).

**Limitations.**
- **L1** The draw knowledge is the exact posterior; roots are Unsupported while it exceeds its bounds (components or the
  2 MiB byte cap) or after an ambiguous grid pick until knowledge recovers on a full shuffle or an empty pile.
  Search carries public card-class changes into the branch posterior and coalesces
  agreeing top and bottom references to the same card, including a grid pick of a unique class.
  A drawable member can share a historical family with retired purged repeats when
  no continuation or card rule uses that linkage. Search removes those retired links
  from the sampled world. Active family dependencies and drawable cards with unpublished
  purge disposition, such as an Anger copy produced by a purged repeat, still fail closed.
- **L2** Hidden intents (Runic Dome, M40c). The view hides intents, intent damage, hits and category. Under the
  convention below, the belief conditions on each executed move's identity. For each enemy the combat records the public
  inputs of the roll that made its current hidden move: the history of executed moves and public overrides, the memory
  before the roll, and the living actors' HP and slots, the turn and the player's Constricted flag. It never records a
  roll's output. The root replays those rolls through the gameplay move selection with the zero stream, and each
  sample replays them with its research stream (R4). Each hidden move is therefore drawn from its roll law given public
  history. Moves overwritten before they execute (a Byrd grounded, a Shelled Parasite's armor broken, a Darkling or the
  Awakened One downed, a large slime split) and earlier Writhing Mass re-rolls are never read again; the root keeps a
  fixed public stand-in in their place. A Looter or Mugger branch drawn at its second Mug is redrawn at 1/2. An enemy
  that dies before its queued move comes up (for example to Poison at the start of the enemy turn) never executes it,
  so that move stays hidden and is replayed like any other. Memory a roll writes that depends on the move (Book of
  Stabbing, Champ, Bronze Orb, Nemesis, Time Eater, Corrupt Heart) comes from the replay.

  Under Runic Dome a root is refused:
  - while a card read a hidden intent (Spot Weakness, Go for the Eyes or Fear No Evil on an enemy whose moves are random),
    until that move executes: "a card read a hidden intent";
  - after an executed move that a watching player cannot identify, while a pending roll still reads it: "an executed
    enemy move was not identifiable". These are Spire Growth quick or smash and Maw nom or slam under Intangible,
    Buffer, Torii, Tungsten Rod or damage of at most 5, and any move an enemy is still executing when it drops to 0 HP,
    since that cuts its remaining hits;
  - for the rest of an enemy's life once its Louse Bite or Darkling Nip has been shown by damage, or once a Darkling's
    own attack was cut short: "a hidden pre-rolled value was shown by damage";
  - for any change the record cannot classify, and for an enemy without a record: "hidden intents are not modelled";
  - if a redrawn world holds an enemy move history that the species' own move selection cannot produce: "a redrawn
    hidden-move world is not a valid combat state". This is a backstop (spire-3zm) and no supported content is known to
    reach it.

  The fixed stand-in for a move an enemy was executing when it dropped to 0 HP is the first of the species' attacks that
  its move cycle allows after the public history so far. For Spire Shield and Spire Spear that is the move the cycle
  forces at that position, so every redrawn world stays a history the game can reach. Species without a fixed cycle keep
  their first attack. When no attack fits, the record cannot classify the change, and the root is refused as "hidden
  intents are not modelled".

  Every refusal and every record entry is a function of public history. Exact conditioning on card reads, and narrowing
  a pre-roll on executed damage, are not modelled.
- **L3** Sampling only: there is no chance-node enumeration or probability API.
- **L4** The horizon is the combat: a branch ends at the combat's own terminal (final HP `hp_after_cleanup`, no settlement
  effects, no reward sampled).
- **L5** Pre-roll laws are the setup laws. The consistent sets narrow only on the intent value published at a decision or
  selection boundary. They do not condition on the damage a move deals: a blocked hit, Torii, Buffer, or modifiers that
  change during the enemy turn can make that value differ from the last published intent (M34s-b ruling D2).
- **L6** The belief knows more than the view shows. The exact draw knowledge is finer than `known_draw`/`known_draw_bottom`,
  and the consistent sets are not published. Everything the belief uses is public history the player has seen, but a policy
  that reads only the view sees less. Under Runic Dome (L2) the belief also conditions on each executed move's identity,
  which a player watching the game sees from the move-name banner and the move's visible effects. The Standard observation
  does not encode it.
- The allow-list still denies randomly targeted autoplay frames and their repeats (Havoc, Mayhem, Distilled Chaos,
  Omniscience; above). Branches refuse picks among identical draw-pile copies that the label-free rule does not cover
  (two-pick Seek+, Frozen Eye, copies in separate public segments or with partial top-exclusion, mixed published copies; above). M34s itself does not batch branch steps; M35 adds the extension documented below.

## Batched public search (M35)

`PublicSearch::step_many` steps distinct live branches in one call. It preflights every entry before mutation, then
dispatches each branch's own world through the same resolver as `step`. Per-entry outcomes are returned in input order;
one branch fault freezes only that branch. Results, tokens, counters and accepted-action histories do not depend on input
order, grouping or worker count. `with_workers(n)` selects the lazily shared pool for `n > 1`; `n=1` is serial. Branch
creation and forks remain separate operations.

Python uses `public_search(research_seed, ..., workers=1)` and
`NativePublicSearch.step_many(branches, tokens, actions, *, view="full")`. The `full` view is the default; `mask` skips
observation encoding. The native call returns stacked observations (or a mask-only view), masks, tokens, rewards, terminal
flags, info and per-entry fault details. Whole-call preflight failures leave all branches unchanged, including duplicates,
foreign/closed/faulted/terminal/truncated branches, stale tokens and insufficient total-step budget. `RunBudgetError`
represents an exhausted budget in Python. The M34s public-knowledge, privacy and search contract is unchanged; see the
[M35 batching contract](batching.md#batched-public-search-m35) and the [M35 profile](milestones/m35-batching.md).

## Native playouts (M41)

`PublicSearch::playout_many(requests, config)` advances distinct live branches in one native call, on the search's worker
pool, until each combat ends, reaches `max_steps_per_branch`, reaches the call cap `config.max_steps`, or meets a declared
stop. Every move follows a declared public rule (`spire-gym-public-playout-v1` by default, or
`spire-gym-public-playout-tiered-v1`). No observation is encoded per step.

**Rules (M41, M42).** Two declared public rules are available:

- `uniform_exclude_verbs` (`PUBLIC_PLAYOUT_RULE_ID = "spire-gym-public-playout-v1"`, default): picks uniformly among the
  legal actions whose Standard verb is not excluded; when none remain, picks uniformly among all legal actions.
  `PlayoutRule::uniform_exclude_verbs(names)` resolves names from the Standard `verb` vocabulary when the rule is built.
  Unknown names and `padding` are rejected. `PlayoutRule::default()` excludes `end_turn` and `discard_potion`. An empty
  list means every legal action.
- `tiered_verbs` (`PUBLIC_PLAYOUT_TIERED_RULE_ID = "spire-gym-public-playout-tiered-v1"`, M42): takes two disjoint
  caller-supplied Standard verb sets, `never_verbs` and `last_resort_verbs`. It picks uniformly among legal actions
  outside both sets; if none remain, uniformly among `last_resort_verbs`; if none remain, uniformly among all legal
  actions. `PlayoutRule::tiered_verbs(never_verbs, last_resort_verbs)` rejects unknown names, `padding`, and any verb
  present in both sets. `PlayoutRule::default_tiered()` sets `never_verbs` to `DEFAULT_PLAYOUT_NEVER_VERBS`
  (`use_potion`, `discard_potion`) and `last_resort_verbs` to `DEFAULT_PLAYOUT_LAST_RESORT_VERBS` (`end_turn`), keeping
  potions out of playouts while ending the turn whenever no card or selection is legal.

Both rules read only the branch's legal table, through each action's Standard verb, and the playout research stream.
They read no card identity, draw order, intent, gameplay RNG or other hidden state.

**Research stream.** The pick at a branch's `n`-th accepted action draws from
`HMAC(sample key, "spire-gym-public-search-v1/playout\0" || playout_seed || n)` with the research sampler that the belief
sample and the identical-copy pick use (`spire_core::run::research_playout_pick`). The sample key derives from the
research seed, the root digest and the sample index `k`. The stream is therefore disjoint from gameplay RNG and from the
belief, identical-pick and hidden-move streams. It is reproducible, and it does not depend on branch ids, worker count,
input order, grouping or call splitting. Branches of one sample `k` draw common random numbers at equal step counts. A
nonzero `playout_seed` gives independent playouts from equal positions. A fork replays its parent's choices under seed 0.
Because each step `n` derives an independent key from `(sample key, playout_seed, n)`, when only one action is eligible
in the chosen pool (`bound == 1`), `research_playout_pick` returns `0` without computing an HMAC or drawing from the
stream; this has no effect on later steps `n + 1` and is identical for both `uniform_exclude_verbs` and `tiered_verbs`.

**Semantics.**

- *Preflight.* The call fails as a whole, with no effect, on any of the following:
  - a duplicate entry, or the same branch, status, stale-token or compact action-capacity errors as `step`;
  - `max_steps == Some(0)`;
  - a worst-case step count (each branch's remaining `max_steps_per_branch`, capped by `max_steps`) that exceeds the
    remaining `max_total_steps`.

  Only attempted steps are charged.
- *Mask stepping.* Each step runs the same Mask transition as `step(.., BranchView::Mask)`: the shared resolver, the
  combat-scope terminal, the published decision and the action-capacity check. The branch record is settled before the
  next step.
- *Equivalence.* A playout equals stepping the same branch one action at a time with
  `playout_action(branch, rule, seed)` followed by `step(.., Mask)`. That covers trajectories, accepted actions, tokens,
  counters, rewards, flags and faults. Full-view stepping matches too, except where only Full publication would fault,
  for example a value outside a compact dtype range: Full stepping faults with `encode` there, while a playout continues
  as Mask stepping does.
- *Stops.* `HIDDEN_ORDER_PICK` covers a pick among identical draw-pile copies that the M40a rule cannot make label-free.
  `NO_LEGAL_ACTION` is a defensive case for a live boundary without a legal action. Either stop ends that branch's
  playout with `end_reason = "refused"` and the code in `refusal`. Nothing is applied or retried, and the branch stays
  live with its token unchanged. A repeat call refuses again. A resolvable identical-copy pick is applied as `step`
  applies it.
- *Faults.* A fault freezes only its branch. Engine, `encode` and caught-panic faults are settled as in `step_many`,
  with the same stages and the same accepted-prefix rule. Siblings are unaffected.

**Results.** Each `BranchPlayoutOutcome::Finished(BranchPlayout)` has:

- `token`;
- `reward` (terminal reward, else 0);
- `terminated` and `truncated`, exactly as the last step would report them;
- `end_reason`: `victory`, `death` or `escaped`; `step_limit` (`truncated`); `max_steps` (call cap, branch live,
  `truncated` false); or `refused`;
- `refusal`;
- `steps` (in this call) and `branch_steps`;
- `summary`: player HP, max HP and gold (`player_gold`), each enemy row's HP and max HP for the enemies the Standard
  view publishes (in row order), and slot-indexed Standard `potion` vocabulary ids (`potions`: `0` for an empty slot,
  `> 0` for a held potion, matching `observation["potions"][:, 0]`).
  **Terminal cleanup HP guarantee:** for every terminal branch (`terminated == true`), `player_hp` equals the combat's
  `hp_after_cleanup` (matching `observation["player"][11]` and `info["hp_after_cleanup"]`). Combat-end hooks (Burning
  Blood, Black Blood, Self Repair, including on Smoke Bomb escape) have already applied; Run-settlement-only hooks (such
  as Meat on the Bone) do not run in combat scope.

`PublicSearch::enemy_capacity()` and `PublicSearch::potion_capacity()` give the enemy and potion row widths of the
search's view.

**Python.** The native methods are:

- `NativePublicSearch.playout_many(branches, tokens, *, rule="uniform_exclude_verbs", exclude_verbs=None,
  never_verbs=None, last_resort_verbs=None, max_steps=None, playout_seed=0)`. It releases the GIL for the native call.
- `NativePublicSearch.playout_action(branch, *, rule="uniform_exclude_verbs", exclude_verbs=None, never_verbs=None,
  last_resort_verbs=None, playout_seed=0)`.

The facade methods are `PublicSearch.playout_many(branches, *, ...)` and `PublicBranch.playout_action(*, ...)`.
Verb lists must be a `list` or `tuple` of Standard verb names (bare `str`, `bytes` or `set` are rejected).
`exclude_verbs` is accepted only with `rule="uniform_exclude_verbs"`; `never_verbs` and `last_resort_verbs` are accepted
only with `rule="tiered_verbs"`. For `tiered_verbs`, `never_verbs=None` and `last_resort_verbs=None` each independently
select their own default (`("use_potion", "discard_potion")` and `("end_turn",)`), while `()` or `[]` selects an empty
set; any overlap (including between one supplied set and the other's default) raises `RunInputError`.

```python
result = search.playout_many(
    live_branches,
    rule="tiered_verbs",
    never_verbs=("use_potion", "discard_potion"),
    last_resort_verbs=("end_turn",),
    max_steps=80,
)
# Held potion vocab ids for branch i (matching observation["potions"][obs["potions_occupied"] == 1, 0]):
held_potions = result["potion_kind"][i][result["potion_present"][i].astype(bool)]
```

The result dict contains:

- `rule_id` (`"spire-gym-public-playout-v1"` or `"spire-gym-public-playout-tiered-v1"`);
- `tokens` `(N, 2)` uint64;
- `rewards` int32;
- `terminated` and `truncated` bool;
- `steps` and `branch_steps` uint64;
- `end_reason`, which adds `fault`;
- `refusal`;
- `player_hp` and `player_max_hp` int32 (`player_hp` equals `hp_after_cleanup` when `terminated` is true);
- `player_gold` uint32;
- `enemy_hp` and `enemy_max_hp` `(N, E)` int32, with `enemy_present` int8 marking summary rows;
- `potion_kind` `(N, P)` int32 and `potion_present` `(N, P)` int8 (`1` where a slot holds a potion, `0` for empty slots,
  padding or fault rows);
- `fault`, which uses `step_many`'s dict shape.

The facade also returns object arrays with `_refusal` and `_fault` masks, and updates each non-faulted branch's token.
Fault rows are zero apart from their step counts.

A caller scoring one-move search as "terminal reward, else half the HP balance" takes the root action with `step_many`,
then calls `playout_many(live, max_steps=playout_steps)`. The balance reads the summary columns, which equal the published
`player` and `enemies` rows. [`examples/public_playout.py`](../examples/public_playout.py) shows this pattern, and its
`--benchmark` option compares it with the lock-step `step_many` loop that evaluates the same rule in Python.

Measured with that example's `--benchmark` (2026-11-25), 32 samples per legal root action and up to 80 playout steps,
Ironclad A20 standalone starts and a Standard Run's first combat (normal creation, A20); release extension; one
16-core host; not gated:

| Workload | Workers | `step_many` dense | `step_many` compact | `playout_many` | Ratio to compact |
| --- | ---: | ---: | ---: | ---: | ---: |
| Jaw Worm | 1 | 303 | 403 | 1924 | 4.8× |
| Jaw Worm | 4 | 441 | 512 | 6201 | 12.1× |
| Cultist | 1 | 376 | 485 | 2259 | 4.7× |
| Cultist | 4 | 438 | 624 | 7169 | 11.5× |
| Gremlin Nob | 1 | 402 | 524 | 2504 | 4.8× |
| Gremlin Nob | 4 | 568 | 668 | 7703 | 11.5× |
| Run, first combat | 1 | 309 | 391 | 1717 | 4.4× |
| Run, first combat | 4 | 440 | 513 | 5651 | 11.0× |

Values are playouts per second (3 decisions per cell). The lock-step baseline evaluates the same rule in Python
with its own RNG, so trajectories and step counts differ slightly between methods. With 4 workers, CPU time per
decision was 0.08–0.12 s for `playout_many` and 0.46–0.76 s for the baseline. Raw rows have the schema
`spire-gym-m41-playout-benchmark-v1`.

Measured with `examples/public_playout.py --benchmark-tiered --samples 32 --playout-steps 80 --workers 1 4 --repeats 3`
(2026-11-26), comparing `tiered_verbs` against `uniform_exclude_verbs` on identical roots (release extension, one
16-core host; not gated; schema `spire-gym-m42-playout-benchmark-v1`):

| Workload | Workers | `uniform` playouts/s | `tiered` playouts/s | `uniform` steps/s | `tiered` steps/s | Playouts ratio | Steps ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Jaw Worm | 1 | 1909 | 1911 | 39680 | 39703 | 1.00× | 1.00× |
| Jaw Worm | 4 | 5985 | 6132 | 124373 | 127437 | 1.02× | 1.02× |
| Cultist | 1 | 2254 | 2259 | 41406 | 41492 | 1.00× | 1.00× |
| Cultist | 4 | 7044 | 7114 | 129405 | 130685 | 1.01× | 1.01× |
| Gremlin Nob | 1 | 2481 | 2487 | 42563 | 42671 | 1.00× | 1.00× |
| Gremlin Nob | 4 | 7646 | 7617 | 131178 | 130684 | 1.00× | 1.00× |
| Run, first combat | 1 | 1714 | 1721 | 37919 | 38069 | 1.00× | 1.00× |
| Run, first combat | 4 | 5685 | 5474 | 125777 | 121102 | 0.96× | 0.96× |
| Jaw Worm (2 potions) | 1 | 3626 | 1954 | 46632 | 39932 | 0.54× | 0.86× |
| Jaw Worm (2 potions) | 4 | 10593 | 6389 | 136222 | 130570 | 0.60× | 0.96× |

On potion-free workloads both rules execute identical trajectories at ~1.00× speed (zero measurable rule overhead). On
`Jaw Worm (2 potions)` (Fire Potion and Block Potion), `tiered_verbs` preserves both potions, producing longer fights
(19,620 vs 12,345 steps across 960 playouts) rather than rule overhead.

## Tactical starts (M34s-c)

A `standard-combat-v1` entry starts one of three ways, labelled `start_kind` in its catalog descriptor entry and in every
reset's `info`. No start is ever presented as something it is not: a synthetic position is never labelled reachable.

| `start_kind` | Input | Claim |
| --- | --- | --- |
| `fresh_start` | owned resources and an encounter | native-consistent owned resources; no reachability claim |
| `synthetic_position` | the same plus a `position` | native-consistent synthetic state at the opening decision; never reachable or authentic gameplay |
| `reachable_recipe` | `{"recipe": {"record_sha256", "steps"}}` | reachable under Standard: the record prefix is the independently checkable history; hidden state is re-sampled, not the record's |
| `branch` | a search branch (M34s-b) | a public-belief sample of a root |

**Bottled relics** (PM ruling, M34s-c). An entry that owns Bottled Flame, Bottled Lightning or Bottled Tornado names its
bottled deck card: `"bottled_cards": {"bottled_flame": {"card": "bash", "upgrades": 0, "misc": 0}}` (a purgeable deck card of
the bottle's type, the rule of the relic's pickup selection; the lowest instance of that row). The bottled card is in every
opening hand, as native. An owned bottle with no card is named explicitly, `"bottled_flame": null` (native when no card was
eligible at pickup, or the bottled card was later removed, for example by Vampires); an owned bottle missing from
`bottled_cards` is `Input` naming the field. Before M34s-c a standalone entry's bottle linked no card, so its card was not
innate (a part-a divergence, fixed here).

### Positions (`spire-gym-combat-position-v1`)

```json
"position": {
  "enemies": [{"slot": 0, "hp": 209, "block": 0, "powers": {"strength": 2}}],
  "player":  {"powers": {"feel_no_pain": 3}, "block": 0, "energy": 3, "stance": "calm", "mantra": 5, "orb_slots": 3, "orbs": ["frost", "lightning"]},
  "piles":   {"hand": [{"card": "bash", "upgrades": 0, "misc": 0, "generated": false}], "draw_top": [], "draw": [], "discard": [], "exhaust": []}
}
```

Every field is optional. A position describes the **opening decision** of a native start and is applied in two places, so
every mechanic sees a native-consistent history (core owner `combat::position`):
1. **Enemy fields at setup.** `hp` and listed `powers` are the setup's initial values, installed after the HP roll and before
   the opening move selection (`enemies::setup_with_overrides`): the opening intent is chosen from the edited state (a Champ at
   209 of 420 HP opens with Anger) and no damage event is implied (split, wake-on-damage, Curl Up and threshold mechanics start
   from these values). Native opening effects then act on the edited setup (burning Max HP, Neow's Lament, Preserved Insect,
   Mercury Hourglass, start relics). Listed enemy powers are re-asserted at the opening decision (final amount = listed; 0
   removes) and `block` is set there (the entry requires setup block 0, and no opening roll reads block).
2. **Player and pile fields after the native opening.** At the native opening's first main decision, `Combat::apply_position`
   (one owner, on a scratch copy) applies the overwrite table below, refreshes intent and card values, resets public
   knowledge and runs `validate_runtime`. If the native opening stops anywhere else (Toolbox's offer, Gambling Chip's
   discard, any opening selection), the position is `UnsupportedBoundary`.

**Overwrite table.**

| Family | Rule |
| --- | --- |
| Opening-generated cards (Ninja Scroll Shivs, Pure/Holy Water Miracles, the Enchiridion card, Mark of Pain Wounds, any non-deck card) | with `piles`: removed and de-issued; listed generated cards are issued anew (ids from max issued + 1) |
| Piles | `piles` is all-or-nothing and replaces every pile: `hand` (≤ 10, left to right), `draw_top` (known top cards, top first), `draw` (an unordered multiset), `discard` and `exhaust` (oldest first). Every entry deck card appears exactly once (deck rows match `(card, upgrades, misc)`; deck cards are rebuilt as at entry); generated rows come from the allowlist below |
| Innate / bottled | every deck card a native opening forces into the hand must be in `hand`, else `Input` |
| Empty hand | an empty `hand` that the engine's hand-emptied seam would refill before publishing (Unceasing Top with cards to draw) is `Input`: native never publishes that decision |
| Draw order | the gym's: the draw multiset in canonical order, shuffled on the session's shuffle stream; `draw_top` placed over it, known |
| Draw-time effects | each hand card passes the shared draw callback in hand order: Confused / Snecko Eye costs roll on the session's card stream, Eviscerate's price; Void or Endless Agony in hand, or a Status/Curse in hand under Evolve or Fire Breathing, are `Input` (v1) |
| Relic-start player powers (Vajra, Akabeko, Bronze Scales, Clockwork Souvenir, Oddly Smooth Stone, Data Disk, Fossilized Helix, Sling of Courage, Red Skull) | kept unless listed; a listed power is set (0 removes) |
| Position-set Weak, Vulnerable, Frail | `skip_first` and `monster_source_grace` false: the first end of round decrements them |
| Scalars (`block`, `energy`, `stance`, `mantra`, `orb_slots` + `orbs`) | replace the native values when listed; `stance`/`mantra` need Watcher card laws, `orbs` a combat with orb slots |
| Relic counters and armed flags (Pen Nib, Nunchaku, Ink Bottle, Kunai, Shuriken, Ornamental Fan, Lantern, Necronomicon, …) | never set by a position: the native opening's values (none depends on the hand or piles at the opening decision) |
| Ledgers | drawn this turn = the hand; played and discarded this turn empty; with `orbs` listed, the Frost and Lightning channel totals equal the listed orbs of each kind (PM ruling: every orb channelled this combat, none evoked) |
| Public knowledge | reset: the draw knowledge is the known `draw_top` prefix over one bag; `revealed_order` is the hand; pre-roll sets are cleared and re-observed at the position's own boundary (the native opening's decision is never published) |

**Allowlists (fail closed).** Player powers (whole state is the amount): `strength`, `dexterity`, `focus`, `weak`,
`vulnerable`, `frail`, `artifact`, `thorns`, `metallicize`, `plated_armor`, `vigor`, `demon_form`, `feel_no_pain`,
`dark_embrace`, `barricade`, `juggernaut`, `rage`, `noxious_fumes`, `a_thousand_cuts`, `after_image`, `envenom`, `accuracy`,
`infinite_blades`, `storm`, `static_discharge`, `heatsinks`, `loop`, `mental_fortress`, `rushdown`, `like_water`, `devotion`,
`battle_hymn`, `energized`, `draw_card_next_turn`, `next_turn_block`, amounts in the engine's own power domains. Enemy
powers: `strength`, `vulnerable`, `weak`, `poison` (start relics) for every species; the entry's declared burning buff
(`metallicize` for `burning: "metallicize"`, `regenerate` for `"regeneration"`), listed on every member with one amount, as
the native start applies it; the species' own amount-only setup powers (`artifact` on Deca, Donu, Spire Shield, Spire
Spear, Bronze Automaton, Spheric Guardian and Sentry; `thorns` on Spiker; `strength_up` on Orb Walker; `spore_cloud` on
Fungi Beast; `plated_armor` on Shelled Parasite; `metallicize` on Lagavulin). Powers that only a species' own move applies
(Gremlin Nob's Enrage, Cultist Ritual, …) and structural powers (Curl Up, Split, Mode Shift, Flight, …) are rejected.
Enemy edits need a fixed formation whose species are seed-independent: the shapes encounters (Three Shapes, Four Shapes,
Sphere and Two Shapes) choose each slot's species from the seed and reject `enemies` (one predicate,
`enemies::seed_chosen_species`, shared with setup). `slot` is the formation index, the setup order (Reptomancer: Dagger 0,
Reptomancer 1, Dagger 2), not the view's `logical_slot`; the same index names the enemy at setup and at the opening
decision. `hp` is 1..= the species' minimum max HP at the ascension (so every seed admits it). Generated cards: Wound, Dazed, Burn, Slimed,
Void (never in hand), the Silent's Shiv, and the Watcher's Miracle, Insight, Smite, Safety, Through Violence, Expunger,
Beta and Omega.

**Never an input:** draw order, seeds, streams, intents, AI memory, card instances or handles, the turn number (each rejected as `Input` naming
the field), relic counters, HP, max HP or items (the entry's owned
resources). Any other unknown key is `Input` naming its object level and the admitted keys. Every check runs before any
state change: static checks at catalog parse, then one trial construction. A position rejected at reset (`Input`, including
a setup override the rolled formation cannot take, or `UnsupportedBoundary`) changes nothing: the session's boundary,
token, seed and ordinal are untouched. An engine fault during entry freezes the session, as for every start.

### Reachable recipes

A recipe entry is `{"id": ..., "recipe": {"record_sha256": "<hex>", "steps": N}}`; its record comes from the records map passed
with the catalog (`CombatTrainingCatalog::standard_from_json_with_records(catalog, records)`, Python
`StandardCombatEnv(catalog, records=[bytes, ...])`), matched by SHA-256; each record ≤ 8 MiB, all records ≤ 64 MiB. At load,
once per entry: bad bytes, a missing or unmatched record, a non-Standard record or a prefix past the record is `Input`; a
record from another identity (for example a pre-M34s Standard record, [Records](#records-and-semantic-replay)) or a
diverging prefix is `IncompatibleReplay`; a prefix that does not stop at a supported combat decision is
`UnsupportedBoundary`. `RunSession::from_record` replays the prefix and the combat's `PublicRoot` (M34s-b) is cached; the
record's own world is discarded. Each reset samples one world from that root keyed by the reset's seed, partition and episode
ordinal (`run::research_start_key`, label `spire-lab-research-rng-v1\0belief-v1\0start\0`; explicit seed ⇒ ordinal 0,
implicit reset ⇒ ordinal + 1): every reset shows the same first view, different seeds give different hidden draw orders, and
resets never follow the record's hidden future.

**Measured costs (M34s-c; release, ignored measurement `tests::m34s_recipes::tactical_start_costs`, not gates).** A recipe's
load (record parse, prefix replay and public root; once per entry) took a median of 4.7–5.0 ms for a 3-step A20 prefix, of
which the Standard Run creation dominates; it grows with the prefix length as the replay does. A recipe reset (one belief
sample and publication) took a median of 76–116 µs across the four characters. A synthetic position's reset (the native
opening plus `apply_position`) took 163 µs against 151 µs for the same fresh start (Ironclad A20, Gremlin Nob).

### Paired starts and lessons

Starts are deterministic in `(entry, seed)`: two sessions (or two policies) reset with the same entry and seed see identical
initial observations, and identical actions give identical trajectories. `examples/tactical_lessons.py` builds the two c0
lessons (an Ironclad exhaust engine against Gremlin Nob before Enrage; a Silent poison turn against Jaw Worm), a recipe and
paired evaluation starts.

## Privacy and ownership

The encoder reads only `PublicDecision` and `PublicMap`. Public means what the player currently sees, or has been shown
and is entitled to remember (for example the known draw order, or event cards that were revealed and flipped back). Tests
cover Runic Dome, the A20 second boss (not named before its room), card-reward children (hidden until opened), undisplayed
event captures, and the absence of seed, RNG and cursor from the spec, info and descriptor. Observations, records,
checkpoints and Python arrays never alias live state, including across restore and fork.

## Base for M34s

M34s (spire-dxo.71) builds on this contract. Part a changed it as listed above (the Standard fingerprint, draw rows, card
lifecycle columns, the intent display, the Standard combat view and `standard-combat-v1`); parts b and c add belief
branching and tactical starts:
- **Roots.** M34s branch roots are public roots of live sessions: the public decision plus public knowledge. An
  `ExactCheckpoint` is never a source for public branching (it holds hidden state); `exact_*` tools stay exact-world tools.
- **Sessions.** `exact_fork` gives independent sessions with their own tokens, ownership and record.
- **Randomness.** The root-keyed HMAC domain `spire-lab-research-rng-v1` (core `RESERVED_RESEARCH_RNG_DOMAIN`) is reserved for
  research draws. It is disjoint from the Run (`spire-lab-run-rng-v1`) and combat stream labels, so research draws can never
  move a gameplay stream. M34 adds no draw API.
- **Hidden state.** Public is player knowledge (above). An M34s belief model resamples exactly the complement.
- **Names.** `exact_*` is reserved for exact-world tools. Public-information operations use other names.
- **Combat view.** The Standard combat view (above) is the observation of every Standard combat session and branch.

## Compact observation (M38e)

An opt-in second encoding of the same public observation with fewer bytes. The dense
`spire-gym-standard-run-observation-v1` stays the default and is unchanged.

**What is the same.** The groups, columns, column order, vocabularies, `semantics`, references, the padding rule
(value 0, known 0, occupied 0), the unknown-reference rule (−1, known 0), row order and the action index (= core candidate
index). `known`, `_occupied` and `action_mask` stay `int8`.

**What differs.**
- Rows are limited by the capacities. The preset is `standard-compact-v1` (table below). `known_draw` rows are sized by
  `combat_cards` and `combat_card_offers` rows by `offers`, as in the dense layout. The action space is
  `Discrete(actions)`.
- Values are `int16` or `int32` per group (table below). Each column's `low`/`high` is the dense domain clipped to the
  dtype.
- Identity: schema `spire-gym-standard-run-observation-compact-v1`, its own fingerprint domain, `semantics.capacity_preset`
  `standard-compact-v1`, and two extra semantics keys, `layout` and `dense_schema`. At the same capacities the compact
  descriptor differs from the dense one only in these keys, the value dtypes and the clipped bounds.

**Equivalence.** Whenever compact encodes, casting its values to `int64` and zero-padding its rows to the dense
capacities gives the dense observation of the same boundary, byte for byte. Neither layout adds or drops a public fact.

**Opting in.**
- Python: `RunEnv(..., observation="compact")`, `RunVectorEnv(..., observation="compact")`,
  `NativeRunSession(..., observation="compact")` and `NativeRunBatch(..., observation="compact")`. The default is
  `"dense"`. `"compact"` with a non-Standard profile, or any other value, is `RunInputError`. `capacities=None` means
  `standard-compact-v1`; a dict overrides groups of that preset, each 1 up to the `standard-default-v1` value.
  `observation_spec()` and the spaces carry the compact dtypes.
- Rust: `RunSession::new_standard_with_layout(config, RunObservationLayout::Compact)`, usually with
  `config.capacities = RunCapacities::standard_compact()` (`StandardRunConfig::new` keeps the dense preset; compact at
  the dense capacities is valid). `observation_layout()`, `standard_compact_run_observation_spec(&caps)`,
  `record_observation_layout(&record)` and `encode_run_standard_decision_with_layout`. A native compact `RunObservation`
  has the compact shapes with values stored as `i64` (every value was range-checked when encoded); the descriptor dtype is
  the dtype of array transports.

**Capacities (`standard-compact-v1`).** Sized from measured maxima: the 8 supplied Heart routes and the 84-route
A0–A20 supplied sweep, supplied full-length fights, 1,200 random runs per character at A0/A10/A20, and stress and
strong-play fights. The strong-play fights used realistic 20–30-card generation builds against the Heart, Awakened One and
Time Eater, at 999/999 HP with a greedy "play every playable card" policy for up to 40 turns, so their fight lengths are
pessimistic.

| Group | Dense | Compact | Largest measured | Overflow possible? |
| --- | ---: | ---: | --- | --- |
| map_nodes | 107 | 107 | 76 | no |
| map_edges | 742 | 128 | 88 (generator ≤ 90) | no |
| permanent_cards | 1,024 | 256 | 20 (supplied/random), 18 (strong play) | yes, a deck above 256 |
| combat_cards (= known_draw rows) | 1,024 | 512 | 403 (one strong-play fight at turn 30; others 72–176) | yes |
| enemies | 12 | 12 | 5 | no |
| powers | 2,048 | 128 | 30 | yes |
| relics | 256 | 256 | 149 (full relic union) | no |
| potions | 16 | 16 | slot 5 (positional) | no |
| offers (= combat_card_offers rows) | 512 | 128 | 20 | no (at most 20 rows; a shop at most 15) |
| selection | 1,024 | 512 | 81 | yes |
| orbs | 10 | 10 | 10 | no |
| actions | 2,048 | 576 | 81 | yes (a selection above 574 rows) |

One edge fails closed rather than fit. Known-draw rows can exceed the physical draw cards by one, because a top and a
bottom fact may name the same card, so a combat with all of its 512 card rows in a fully known draw pile faults as
`known_draw` (the dense layout has the same coupling at 1,024).

Per slot the compact arrays are 136,842 bytes (17.9% of the dense 763,720); native `i64` rows are 280,438 bytes.

**Dtypes.** `int16`: `map_edges`, `current_node`, `potions`, `selection`, `selection_counts`, `actions`, `combat_state`,
`known_draw`, `stance_choices`, `combat_card_offers` (vocabulary and row indices, flags, small enums and bounded counts).
`int32`: `context`, `player`, `map_nodes`, `permanent_cards`, `combat_cards`, `enemies`, `powers`, `relics`, `orbs`,
`offers`, `room_params`. Six of the `int32` groups hold counters the engine does not clamp (floor, combats entered and
settled, gold, turn, card and offer upgrades, offer prices and amounts). Reaching 2^31 would take on the order of 10^6 to
10^9 accepted actions in one episode; the encoder checks every value against its dtype, so a value that did not fit would
be a typed fault, never a wrapped value.

**When a state does not fit.** Nothing is truncated or dropped; the encode fails closed through the existing paths:
- A row overflow is `Capacity { group, required, capacity }` with the row group. `known_draw` and `combat_card_offers` are
  sized by the `combat_cards` and `offers` capacities and reported under their own names; `combat_cards` is checked
  first, so it usually fires before `known_draw`.
- A value outside its dtype is `Capacity { group: "<group>.<column>", required: |value|, capacity: the dtype maximum }`
  (for example `player.gold`). It is only reachable if an unclamped counter passes `int32`.

| Operation | Returned / retained error | Record fault | Batch slot |
| --- | --- | --- | --- |
| A step that commits, then overflows | `DeliveryFault("post-step Run encoding failed")`; Python `RunFaultError` with that text | `committed: true`, `kind: Capacity` with the group | stage `encode`, "post-step Run encoding failed" |
| A reset or autoreset that overflows | `Capacity` itself; Python `RunFaultError("Run capacity <group>: <required> > <capacity>")` | `committed: false`, same capacity object | stage `reset` / `autoreset`; native message "Run capacity exceeded", Python message the `RunFaultError` text |

With `record_replay=False` the group is still available from `fault_cause()`. A row overflow does not recur when the
record is replayed or restored under larger capacities (up to `standard-default-v1`); a value fault recurs at any
capacities. For training, use `fault_policy="isolate"` so one slot's overflow does not stop its peers, read
`fault_cause(slot)`, and pass larger `capacities` if needed.

**Records.** The record schema and fields are unchanged. A record names its layout only through
`observation_fingerprint` (distinct domain and schema id, so the two fingerprints cannot collide), so a compact record
replays, restores (`from_record`) and exports compact observations; an older binary rejects it with
`IncompatibleReplay`. A compact and a dense record of the same seed and actions differ only in `observation_fingerprint`
and `config.capacities`. The record codec accepts a value-fault group only in a compact record.

**Checkpoints and batches.** An exact checkpoint, `exact_fork` and an isolate resume keep the layout. `exact_restore` of a
checkpoint from a session of the other layout is `Input` and changes nothing. A batch's slots share one layout (the
existing one-descriptor rule).

**Views.** `combat_view()`, `public_root()` and `public_search()` of a compact session are the dense-dtype Standard combat
view at the session's capacities, exactly what any custom-capacity session gets: its fingerprint is that of the view at
those capacities, not `5d8147e1…`. Standalone Standard combat and PublicSearch
select their compact combat layout independently. See the
[compact combat view](#compact-standard-combat-view-m39b).

## Limits

- No strategy, policy or win-rate claim. The examples (`crates/spire-env/examples/standard_rollout.rs`,
  `examples/standard_run.py`) take random legal actions.
- Batching and vector environments are documented in [batching](batching.md). Checkpoint and branch serialisation;
  turn-N, mid-turn and selection-boundary positions; and setting enemy intents,
  AI memory or relic counters are not covered (M34s-c limits, [below](#tactical-starts-m34s-c)).
- `standard-combat-v1` is not the original runtime: its terminal is the engine's combat terminal (settlement effects
  that the original applies at victory, such as Meat on the Bone, are Run settlement here and do not apply).
- Source acceptance is not Python delivery proof. Python results count only on a verified built extension (see
  [development](development.md)).
- A Standard random policy often terminates in Act 1. Supplied full-length routes test progression mechanics, not normal
  reach or combat strength. Original-runtime fidelity and source RNG/seed parity are not established.

## From-start Heart acceptance (M36)

Run the focused native acceptance with:

```sh
cargo test --locked --offline -p spire-env m36_heart
```

The matrix is Ironclad, Silent, Defect and Watcher at A0 and A20 (eight routes).
For each character index `i` in that order, A0 uses seed `0xB0 + i` and A20
uses `0xB8 + i`. These are public seeds with default experienced creation and
full Neow.

**What is supplied.** Before the first public boundary the test sets HP and max
HP to 900 and gives all three keys. Then, at every combat decision where an enemy
is above 1 HP, a test-only wound hook (the M34b `m34-diagnostics` hook) deals each
living enemy one fixed hit through the shared resolver that leaves it at 1 HP;
Invincible, Intangible and Buffer still apply. M36 made the hook halve any hit
that a damage modifier would make lethal, so it never kills. The policy's next
attack then finishes the enemy. The supplied fields and hook are test-only
diagnostics, not a public API.

**What this exercises.** Because enemies are reduced to 1 HP, fights are not
really fought: only the Heart, Invincible, Intangible, Buffer and splitting
enemies prolong them. The routes therefore exercise creation and Neow, map
routing, rooms, events, shops, rewards, keys, the Act 3 ending and the A20
double-boss routing, Act 4 and terminal settlement through the public
`RunSession::step`. They do not exercise real combat difficulty, enemy
behaviour over a full fight or combat balance. A route is supplied, not a
policy win.

| Character | A0 steps | A20 steps |
| --- | ---: | ---: |
| Ironclad | 326 | 345 |
| Silent | 331 | 333 |
| Defect | 309 | 329 |
| Watcher | 351 | 419 |

**Grade: native, source-grounded, supplied.** The acceptance validates default
creation and Neow, map and room progression, rewards, keys, the Act 3 ending,
reaching the A20 double boss, Act 4 and terminal settlement for each matrix
cell, with combat bypassed as described above. It
checks HeartVictory on the final Proceed (reward 110), TrueVictory at floor 55
(A0) or 56 (A20), replay, deterministic record construction, semantic pins and
a B=8 SAME_STEP batch twin. It does not establish normal-start reach, combat
difficulty or strength, Python delivery of a Heart route, or original-runtime
fidelity.

An ignored A0–A20 sweep covers 84 supplied routes. It exposed and fixed the
test-only supply-hook lethal-hit defect before acceptance. Two routes reached
the Heart at lower final floors because Secret Portal skipped to the boss;
two policy outcomes died and were reseeded with disclosure. The final sweep
completed 84/84. It is diagnostic coverage, not a normal traversal or routine
gate. The 2026-10-30 scope rule permits a supplied victory; it supersedes the
older spire-dxo.21 ACC language that excluded teleports or injected resources
from full-run success. This section labels the route supplied accordingly.


## Engine bounds

Giant Head's Slow counts completed card plays in the current round. Normal
damage uses the original binary32 multiplier, with a final signed 32-bit
conversion. Slow resets to zero at round end. Live energy gains succeed at the
999 cap. There is no 1,000-action limit.

A native engine bound carries a stable counter, the applicable limit and
the value the operation attempted.

| Counter | Limit | Attempt |
|---|---:|---|
| `slow` | 2,147,483,647 | A completed play attempts to add a stack above the signed 32-bit maximum |
| `generated_card_request` | 999 | One generation request exceeds the limit, for example Transmutation with 999 energy and Chemical X requests 1,001 |
| `issued_combat_cards` | 32,767 (999 in a standalone `standard-combat-v1` opening) | An operation attempts to issue the 32,768th identity, counting the starting combat deck and all previously issued identities. A standalone entry's opening, through its first published decision, keeps the 999 limit |
| `combat_card_identity` | 18,446,744,073,709,551,615 | The allocator attempts the next numeric identity above the unsigned 64-bit maximum |

Native Run and standalone combat errors expose the value through
`engine_bound()`. In Python, an applicable `RunFaultError` has a `bound`
dictionary. The same optional dictionary appears in `fault_cause()` and
applicable [batch reports](batching.md#engine-bound-faults). Its keys are
`counter`, `limit`, `attempted` and, for a power limit, `power_id`. These
reports use exact Python integers. PublicSearch supplies these same fields
for single and bulk faults and redacts retained native work and identities.

A bound reached during resolution is a committed fault. The action can
partially mutate the owner. Replay keeps the last successfully delivered
prefix and records the attempted fault separately where the session supports
fault records. A faulted search branch retains its accepted prefix. The
fault does not deliver a terminal or truncation transition. Explicit reset
and batch replacement use the existing owner-specific policies.

### Additional bounded gameplay counters

| Counter | Boundary |
|---|---|
| `doppelganger_x`, `malaise_x` | 999, including upgrade and Chemical X |
| `power_amount` | 999 on narrow positive stacks, −999 for negative Dexterity, or the relevant signed 32-bit endpoint on arithmetic overflow. The report gives the power ID. |
| `specimen_poison_transfer` | 9,999, the captured transfer amount |
| `maximum_hp`, `heal_amount`, `permanent_cards` | 999 |
| `permanent_card_identity` | 18,446,744,073,709,551,615 for the allocator cursor |
| `gold`, `damage_events`, `frost_channeled`, `lightning_channeled`, `card_upgrades` | 4,294,967,295 |
| `card_damage_base` | 0–3,003 for ordinary card base damage, or 2,147,483,647 for signed arithmetic |
| `card_combined_damage`, `card_block_base` | 10,004 and 1,007 respectively |
| `modified_damage` | 30,012 on the ordinary pipeline, or 2,147,483,647 on the signed stance pipeline |
| `modified_block` | 2,147,483,647 on the signed Watcher pipeline |
| `combat_turn`, `discarded_this_turn`, `deva_energy_gain`, `mantra_amount`, `mantra_gained`, `catalyst_poison_amount`, `snecko_skull_poison_amount`, `rampage_damage`, `windmill_strike_damage`, `perseverance_block` | 2,147,483,647 |
| `masterful_stab_combat_cost`, `masterful_stab_turn_cost`, `self_forming_clay_block`, `champ_selected_turn` | 2,147,483,647 |
| `maw_selected_turn` | 2,147,483,646 |
| `dispatch_effects` | 99,999 executable effects per dispatch. The guard retains attempted ordinal 100,000. |

Costs and targets still determine whether an action can be selected. A
numeric limit on a card or combat potion is reported after the legal
action is selected. Outside combat, Fruit Juice can report the maximum HP
bound while retaining the potion. A staged purchase retains its original
gold and inventory on a bound. An accepted card reward retains the
inserted card if Ceramic Fish's later gold grant hits the gold bound.
The slot's existing committed flag distinguishes these cases.

Self-Forming Clay accrues 3 pending Block per positive HP-loss event. Its
next-turn payout uses the live Block cap of 999. Maw and Champ can report
their own selected-turn limits during the enemy intent roll.
