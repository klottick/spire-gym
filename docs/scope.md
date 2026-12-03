# Repository scope and current direction

## Current scope (release 1.2.9, 2026-12-03)

Spire Gym is a headless, deterministic Slay the Spire (StS1) simulator for external machine-learning tools. The
roadmap is complete, and the public contracts are under the
[versioned freeze](delivery.md#freeze-and-change-protocol).

- **Delivered:** full Standard Runs for Ironclad, Silent, Defect and Watcher at A0–A20. Each run covers Neow,
  generated maps, all 52 events, shops, rest sites, treasure and rewards, Acts 1–3, then Act 4 and the Heart via the
  three keys. All four card pools are included, with colourless, curse and status cards, all relics and potions, and
  every Act 1–4 encounter. The [README coverage table](../README.md#coverage) lists it in full.
- **Interfaces:**
  - the native Rust Run API, with records, replay and privileged exact checkpoints;
  - public-information search (`PublicSearch`) and Standard combat starts;
  - native batching;
  - the Gymnasium facades `RunEnv`, `RunVectorEnv`, `StandardCombatEnv` and `StandardCombatVectorEnv`.

  The older supplied-entry combat surfaces (combat-v1, Gym66 / `IroncladCombatEnv`) and the M9/M10 Run contracts
  stay available and frozen for existing consumers. They are not the scope limit. See the
  [Standard Run API](standard-run-api.md) and [batching](batching.md).
- **Evidence and limits:**
  - Behaviour is source-grounded, from static reading of the decompiled game, and covered by Rust tests, fuzzing
    and A0–A20 traversals.
  - From-start Heart acceptance uses supplied routes and a test hook. It proves progression, not normal-play reach.
  - Maps and RNG are seeded by the simulator, with no claim of original-seed parity.
  - Original-runtime fidelity is not claimed.

  The exact grades are in [delivery claim grades](delivery.md#claim-grades). Known gaps are in
  [delivery limits](delivery.md#7-known-limits-by-surface).
- **Out of scope:** strategy, policies, training, win rates and a playable client. Consumers own those.

Current status and releases are in [work status](work-status.md) and [CHANGES](../CHANGES.md). The dated October
2026 roadmap narrative that used to open this page is archived in
[scope history](handoffs/2026-11-30-scope-history.md). The sections below are the standing goals and approved
direction that the roadmap was built on.

## Approved source-first sequencing amendment (2026-10-16)

The user explicitly approved moving original-game validation to a later promotion
gate rather than blocking Rust implementation. This supersedes earlier requirements
that original combat captures must precede Rust development/handoff. Build from
reviewed, independently worded mechanics, checking ambiguous decompiler details
against bytecode only under applicable access approval; do not copy or mechanically
translate original methods into product code.

The source-first milestone is governed by the
[narrow Rust combat specification](superpowers/specs/2026-10-16-source-first-rust-combat-design.md)
(approved and implemented) and its separately approved
[implementation plan](superpowers/plans/2026-10-16-source-first-rust-combat.md),
not Linux capture readiness. Its core-only handoff is verified; capture-helper/
feasibility work remains deferred.
Rust development, differential testing, then separately scoped native batching,
bindings and benchmarks may precede original captures. This sequencing approval
does not approve an unwritten Rust spec/plan or authorize implementation, training,
new original access/execution, dependencies, staging, commits, pushes or cleanup.

Until reviewed original comparisons satisfy the applicable evidence gates, label
the simulator **source-grounded, not original-runtime validated**. Python/Rust
agreement, invariants and authored cases are implementation evidence, not proof of
original fidelity or demonstrated original-game transfer. Original seed/interaction/
terminal/platform requirements remain requirements for later fidelity promotion;
they are not prerequisites for beginning the source-first Rust milestone. Preserve
all historical evidence and qualifications without retroactive repair.

## Goals, in priority order

1. **A usable gym for external ML consumers.** Deliver complete supported episodes
   with reliable observations/actions/masks, rewards/terminal outcomes, reset and
   replay, thin bindings and native batching. A runnable interface and focused
   correctness checks, not a trained agent, establish the gym milestone.
2. **An optimized, game-correct Rust simulator.** Keep one authoritative engine;
   profile representative release simulation/encoding/batching workloads and state
   the content, resource and fidelity limits of any result. Long-term coverage is
   four characters, Acts 1–4 and Ascension 0–20, with A20 the performance target and
   Heart victory distinct from Act 3 completion. Coverage and throughput do not
   prove original-game fidelity or learned playing strength.
3. **Only the supporting tools needed for those goals.** A readable Python combat
   reference reduces mechanics risk during Rust development; original-game
   comparisons later validate fidelity. They are not competing production
   simulators, a Python optimization project or a general-purpose capture/validation
   platform.

## Headless architecture

- **Rust core:** owned combat state, content/rules, effects, randomness and replay;
  no renderer, Python interpreter, tensor-library or training dependency.
- **Rust environment layer:** scenarios, public observations, legal actions and
  native batching. Keep hot-path work native, not a Python call per effect.
- **Thin bindings and Python interfaces:** numeric batch interchange, Gymnasium
  facades and small rollout examples. Models/training/evaluation are external.
- **Separate offline validation:** original observations, reviewed semantic
  comparison cases and diagnostics; not a runtime dependency of training.

The product is entirely **headless and programmatic**. No graphics, animation,
audio, human-playable client or interactive game UI. Semantic actions and decision
boundaries are APIs, not human input prompts. Original-game observation tooling may
need the original game's own runtime/platform; that does not make the simulator
playable or require a running game, display or Windows connection for training.

Policies use player-visible information, never hidden RNG state, unseen draw order
or privileged evidence metadata. Preserve intended conditional probabilities,
gameplay dependencies and project replay under the approved
[RNG-001 deviation](intentional-deviations.md); original seed/PRNG parity is not the
target. Do not describe the changed joint random process as identical to the game.

## Approved two-level learning direction (2026-10-17)

**Historical external-consumer context, not current repository deliverables.**
The policy/checkpoint/training discussion in this section is retained as history.
The 2026-10-22 boundary above supersedes any requirement to implement ML here.
The gym-facing principle remains one authoritative detailed Rust engine and a
player-visible-information boundary. No external learner implementation or new
callback/training interface is approved by retaining this section.

The user approved **separate combat and run-level policies initially, backed by
one authoritative Rust simulator**, toward one system that can play the full game.
This records the approved architectural direction, not an implemented ML system
or a detailed training/API specification.

### Policies and model boundaries

- **Combat policy:** cards, targets, play order, potion use and ending turns;
  learn to survive while preserving HP and other resources for the run.
- **Run policy:** card rewards and skips, map/path choices, shops, events,
  resting/upgrading and other supported between-combat decisions; learn to build
  a deck and resource position that can win the run.
- Start with separately trainable models/checkpoints so one policy can be frozen
  while evaluating or training the other. Keep interfaces modular and replaceable.
  Shared card/deck/relic representations with separate policy/value heads are a
  later measured option, not an initial requirement. A single unified network is
  also an experiment, not the required architecture.
- Both policies use player-visible information only. Combat decisions may need
  public run context for resource conservation; neither policy may consume hidden
  RNG state, unseen draw order or privileged simulator diagnostics.

### One simulation, two training interfaces

All production gameplay rules, state transitions, randomness and native batching
remain in Rust. Python owns ML training/evaluation and thin numeric interchange;
the Python combat reference remains an offline correctness aid, not a production
simulation layer. The Rust simulator can run without Python.

Combat training can start at a supplied combat state and step individual combat
decisions. Run training can step strategic decisions and delegate each fight to
the combat policy until combat completes, returning the actual resulting run state
including consumed resources and terminal cleanup. The run learner may treat a
fight as one larger transition, but the same detailed Rust combat engine still
executes it; there is no second approximate simulator or initial fixed-HP-loss
shortcut. A learned combat-outcome predictor may be investigated later as a
planning accelerator, with its errors measured against detailed simulation.

### Training progression and common objective

1. Establish combat competence and evaluate it on the supported content.
2. Once run simulation/content is supported, train strategic choices against a
   frozen combat checkpoint to make their consequences more stable.
3. Alternate policy improvements, retaining older checkpoints for robustness and
   evaluating the combined system rather than assuming independent gains compose.
4. Evaluate held-out full runs as support expands, ultimately targeting Heart
   success and playing-strength gains per wall-clock hour; report Act 3 separately.

Combat victory alone is a bootstrap objective, not the eventual full-game target.
HP, potions and other remaining resources affect future success. Card/draft value
also depends on the combat policy's ability to use the resulting deck; account for
this coupling instead of optimizing two incompatible local objectives. Exact
rewards, value targets, model sizes, update schedules and interfaces require later
specification and evaluation; this amendment does not silently set them.

This approval does not expand the current starter-card combat content, require a
full-game engine before the first combat learner, or authorize implementation,
training, dependencies, original access, staging, commits, pushes or cleanup.
Keep the existing progression and obtain separately reviewed specifications/plans
and start approval for later implementation milestones. Original-runtime fidelity
remains unvalidated until its own evidence gates pass.

## Repository boundary and Gymnasium direction (2026-10-17)

The user approved tested Gymnasium compatibility as part of the next batched
combat environment/bindings milestone: thin single-environment and native-vector
interfaces over the same Rust engine and public observation encoder, not a Python
simulation or a Python loop over environments. Concrete interface/reset/action
contracts were specified, reviewed and separately authorized for implementation.
The supplied-entry combat slice now has native batching and tested single/vector
Gymnasium facades with masked actions. This is a bounded interface implementation,
not full-run support or a promise of compatibility with arbitrary learners, mask
conventions or vector adapters; framework-specific adapters are added only when a
selected learner needs them. Fresh candidate-revision extension verification passed
all 167 environment Python tests; the full suite retained the same two baseline
readiness-test failures as main (995 passed), not a fully green suite.

The repository is now named **spire-gym** on GitHub under **klottick**. The user
separately authorized public MIT-licensed repository creation and publication of
the relevant authored files. Local directories, existing package/crate names and
historical documents need not be renamed. ML training, experiments and learner
checkpoints are now explicitly outside this repository's scope, not a deferred
repository-split decision. Existing readiness smoke code and pinned dependencies
are retained unchanged; this boundary clarification is not dependency-removal or
code-migration authorization.
This administrative publication does not authorize new simulation implementation,
training, dependencies, original access, evidence promotion or cleanup.

## Delivery path and current implementation

At the M36 merge, the delivered simulator uses one authoritative Rust engine. The Standard Run supports all four characters at A0–A20 through Acts 1–4 and the Heart, with native sessions, public search, replay and exact in-memory checkpoints. M34 integrated the Run API and M34s integrated combat search and tactical starts; M35 integrated shared batching, worker pools and the Gymnasium facades. Gym66 remains a supplied-entry combat surface. The [milestone index](milestones/README.md) records merge status and links each finite profile.

The public contract is the Rust source plus its versioned observations, actions, records and replay identities. Python/Gym behavior additionally requires a verified matching extension; source merge alone does not prove Python delivery. M36 records the final delivery evidence and freeze. The freeze takes effect at the M36 merge, and subsequent gameplay fixes follow the versioned change protocol in [delivery](delivery.md).

This repository delivers gameplay capability, not strategy, win rate or learned strength. Supplied or constructed outcomes remain distinct from normal-start outcomes. Source-grounded mechanics and reference-informed facts remain distinct from original-runtime observations.

The approved scope's principles remain: reuse implemented owners, preserve explicit unsupported behavior and fidelity limits, and make no original-game claim without original-game evidence. The original-runtime gaps and validation requirements below remain open for any later fidelity-promotion claim.

## Validation scope and stopping rules

The [Linux readiness specification](superpowers/specs/2026-10-16-linux-validation-readiness-design.md)
is supporting work for the next actual StS comparison, not a standalone product.
Before planning helper implementation, identify the concrete next validation case,
intended invocation boundary, observations, unknown runtime/adapter facts and
required approvals. If there is no usable capture path yet, propose a bounded
feasibility investigation rather than building unused generic infrastructure.

Keep necessary identity/privacy checks, timeouts, independent child/descriptor
cleanup and truthful failure retention. Stop readiness work once its required
controls and original-validation handoff are complete, if resumed; do not add
speculative helper layers or block the now-approved source-first Rust path on them.
Do not create new promotion gates without evidence or user-reviewed scope changes,
and do not waive existing gates to claim completion sooner.

Original validation still needs complete supported combats at no fewer than three
original seeds per enemy, the required interactions and both terminal HP
observations, plus applicable adapter/export/load/visibility/non-interference and
Windows gates. Exact conditional AI laws remain required despite RNG-001. Python
self-tests and later Python/Rust agreement cannot replace original observations.
These are future fidelity-promotion requirements, not M36 evidence; see the
[claim grades](delivery.md#claim-grades).

No playable client, generic card-game engine, generic capture framework, unrelated
infrastructure, private game redistribution or installation is implied by scope
approval. Preserve private raw evidence outside Git and historical failures as
recorded. Approval of a written spec permits planning, not execution of a plan
that has not yet been reviewed; no automatic staging, commit, push or cleanup.
