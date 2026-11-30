# Archived scope history — 2026-11-30

> Source path: docs/scope.md, lines 3–142 at base 07445ce7173f1367cf0d292540870e2f0ff33c67. Date: 2026-11-30. Links are kept as recorded (relative to docs/), so some do not resolve from this folder; this archive is excluded from link checks. The current page supersedes this dated narrative, and it also remains in Git at the base commit.
<!-- VERBATIM BODY START -->
## Current repository boundary and priority (2026-10-26)

**Approved progressive delivery:** the [36-milestone roadmap](superpowers/specs/2026-10-22-narrow-gym-milestones-design.md)
supersedes broad family-wave scheduling, not final scope. The user approved the
[migration/M1 execution plan](superpowers/plans/2026-10-22-roadmap-migration-and-m1-combat.md)
and native single-owner start. M1 authored Ironclad A0 combat with damage/Block/
Weak/Vulnerable is accepted, not a normal run. Beads M1–36 are
`spire-dxo.23`–`.58`; M1 `.23`/`.23.1`, M2 `.24`/`.24.1`/`.24.2` and M3
`.25`/`.25.1`/`.25.2`, M4 `.26`, M5 `.27`, M6 `.28` and M7 `.29` are closed.
M7's approved [written plan](superpowers/plans/2026-10-23-m7-ironclad-act2.md) has
an [accepted captured Act2 profile](milestones/m7-act2.md) after ONE independent
milestone review. M8 `.30`/`.30.2` are accepted/closed at the declared [Act3 profile](milestones/m8-act3.md):
native named mechanics/events and same-player normal-start prefix through actual
chest43. ONE fresh independent review found no findings; unchanged reviewed source
and fresh checks confirmed acceptance. M9's approved implementation `.31.2`
now supplies the [accepted captured Act3/Run Gym profile](milestones/m9-act3.md), after
ONE independent milestone review and fresh unchanged-source verification. Actual seed7/11 traces remain losses; supplied
native diagnostics separately cover all three boss50 sources/endings. No strategy
tuning or win-rate gate. M9 is merged in PR45/ad40ee7. The
[M10 written plan](superpowers/plans/2026-10-24-m10-ironclad-heart.md) covers remaining
Ironclad A0 character mechanics, real Act4/Heart and versioned tools; it was approved
for native implementation on 2026-10-24. Native M10 implementation and the
preservation matrix are controller-verified on the final 607-file source baseline.
The fresh Python environment passed 251 tests (235 prior plus 16 Task 28), and
touched-file Ruff/format/`ty` checks passed. The native workspace recorded 1,402
passes and exactly the seven preserved historical failures; scoped M10–M6 filters
and all 17 example/CLI invocations matched their expected results. M10 is accepted
at its declared captured profile after ONE clean independent review and exact-source
verification. M10 merged in [PR46](https://github.com/klottick/spire-gym/pull/46).
The user-approved [M11 Silent combat plan](superpowers/plans/2026-10-25-m11-silent-combat-mechanics.md) is complete at its finite representative Silent A0 scope after one fresh independent review (`m11_milestone_review`; see the [archived work-status record](handoffs/2026-11-11-work-status-history.md)). The [accepted profile](milestones/m11-silent-combat.md) covers Poison, discard, Shiv, retain, copy, and the canonical-resource authored-combat bridge. Its acceptance matrix retained one Blue Slaver/Two Fungi fixture failure; the profile records the exact test and evidence. The bridge bypasses Neow, map generation, and Act 1; it is neither a Silent Gym profile nor a normal-start route, and no Python extension refresh or delivery claim was made. Gym interoperability `.66` merged to main in PR47; its opt-in standalone and common combat-policy interfaces are described in [combat training](combat-training.md). M11 constrained `.66` integration, and the existing combat-v1/M9/M10 contracts remain frozen. The user approved M12's brainstormed design and implementation plan after independent review and released implementation against the accepted post-`.66` baseline. This dated status does not assign a checkout; use the current primary session and Beads.
The [M12 finite Silent Act1 profile](milestones/m12-silent-act1.md) is implemented
on the shared Run/room/resolver/public session owners, with actual normal-start
boss alternatives and a nonterminal Act2Ready cutoff. Independent milestone review
and root verification are complete and M12 is accepted; finite captured pools and
native-only delivery limits remain explicit.

The [M13 finite Silent Acts1–2 profile](milestones/m13-silent-act2.md) is accepted
after one fresh independent milestone review with no findings. It reuses the
shared Run and native session/replay/batch owners, stopping at Act3Ready. The
user-approved six-run coverage amendment has actual entries for all three Act2
boss species, three normal completions and three genuine Deaths. The finite
19-card/13-relic/four-potion scope plus Wound remains explicit; it does not claim
all three boss victories, full Silent pools or refreshed Python delivery.

M14 is accepted at its finite native Silent A0 Acts 1–3 scope after the required
independent review and root acceptance; see the [M14 profile](milestones/m14-silent-act3.md).
The 42 normal-start cases cover actual entry and matching records for all three
Act 3 bosses and real ordinary/elite encounters. Every case ended in Death, so
canonical normal-start completion remains unproven. Six separately labelled
supplied-loadout cases reached full-HP boss Victory, Proceed and Act3NoKeys.
M14 exposes a healthy all-key Act4Ready inspection boundary and makes no public
supplied-start API, full-pool, Act 4/Heart or Python-extension delivery claim.
M15 remains unstarted.

The milestone narratives below preserve earlier scope and acceptance history;
use the [milestone index](milestones/README.md) and live Beads for current scheduling and ownership.

Natural Death remains a valid
episode outcome, not a simulator failure; the six frozen seed-7/11 runs remain early
gameplay losses, not wins. Separate default masked-caller Deaths at 27/67 actions are
not strategy-quality or full-route evidence. The
[M2 implementation plan](superpowers/plans/2026-10-23-m2-shared-combat-mechanics.md)
is user-approved; the [M2 authored combat profile](milestones/m2-combat.md) is
accepted after integrated verification and isolated review, not full-run or
workspace-green acceptance. Only the next milestone is
decomposed. Old unfinished components remain coverage umbrellas, not early gates.
All four characters/A0–20/Acts1–4/Heart and normally reachable content remain the
final target; intermediate profiles state their limitations explicitly.

The [M3 implementation plan](superpowers/plans/2026-10-23-m3-persistent-combat-run.md)
is user-approved; [its authored consecutive-fight profile](milestones/m3-run.md)
is accepted after isolated review with no findings. It connects real fights/resource
settlement, not Neow/map/reward progression or complete content.

The [M4 implementation plan](superpowers/plans/2026-10-23-m4-act1-room-loop.md)
is user-approved; its [accepted room-loop profile](milestones/m4-rooms.md) connects actual
standard starting resources and a named authored nine-floor route/offer profile
to real Neow/map/combat/reward/shop/shrine/campfire/treasure decisions. Normal
random offer/pool generation remains explicitly incomplete. One isolated Luna6
milestone review found no issues; accepted M4 is not Act1/boss acceptance. M5
normal-start-through-Act1 implementation follows the approved plan.

The [M5 written plan](superpowers/plans/2026-10-23-m5-ironclad-act1.md) was approved
with "I approve the plan". Its [accepted native profile](milestones/m5-act1.md)
executes full generated-map/public standard-resource paths through all three
elite/boss alternatives, real rewards/relic children and same-run Act2Ready.
One isolated GPT-6 Luna milestone review found no issues; final core428/7 retains
exactly seven old draft failures. M6 planning `.28.1` is now closed after approval.
Act2Ready is nonterminal with no actions
or success bonus, not complete random pools/Act2 gameplay/full-run acceptance.
No new commit, install or cleanup authority is implied.

The [M6 plan](superpowers/plans/2026-10-23-m6-act2-mechanics.md) is user-approved:
concrete ordinary/all-three-elite/all-three-boss mechanics, actual
summon/card-custody/event effects and a generated-map prefix through floor26.
M5 remains unchanged; M7 retains complete Act2 progression. `.28.1` is closed;
native implementation `.28.2` is accepted/closed after one isolated milestone review.
The [M6 runnable profile](milestones/m6-act2.md) records three normal-start seed7
and three seed11 early-prefix completions, real encounters/events/loot and separate
six-encounter diagnostics. Independent review found no issues at the declared scope. Its floor26 cutoff
is nonterminal/no-action/no-bonus, not a full Act2 or standard-pool success claim.
M7 planning-only `.29.1` is open/unassigned; no M7 product code/start is authorized
until its actual written plan is reviewed. No commit/install/cleanup authority.

The runnable [M1 demonstration](milestones/m1-combat.md) documents its exact
four-card/three-enemy fixture profile, public action API, observed outcomes and
known pre-existing draft failures. It does not establish normal-run support.

**This repository delivers the gym, not ML code.** It owns the headless Rust
simulator, environment/batching layer, thin Python/Gymnasium interfaces, replay,
correctness tests, representative performance checks and small scripted/random
rollout examples. Models, optimizers, training loops, learner checkpoints and ML
experiments belong outside this repository. Earlier ML-first documents are
historical context; their in-repo training requirements are superseded.

The user selected a **full-run gym PoC through Acts 1–4 and the Heart**, rather
than a separately accepted Act 1-only release. It must provide seeded reset,
public observations, legal actions/masks, stepping, rewards/termination, replay
and native batching across the run lifecycle. The user selected all four standard
fully unlocked characters and all Ascension 0–20, A20-primary, not a reduced
Ironclad/A0 profile. Include all normally reachable content, including shared and
off-color acquisition paths. Reuse current combat/batching and qualified research.
The full-run written design and implementation plan are user-approved; explicit
start authority is recorded in closed `spire-dxo.3`. Workspace setup precedes code
edits. User-approved TIME-001 assumes Portal's time condition satisfied while
retaining other eligibility and random selection, without a clock or wait action.

Beads `spire-dxo`/`spire-dxo.1` track the PoC/scope. `spire-8jm` remains the broader
four-character, Acts 1–4, A0–20/A20-primary specification backlog. The custom
selector verifier and inactive standing worker/reviewer claims are deferred.
Completing a generic verification engine or the entire research backlog must not
replace the next runnable gym milestone. Keep unknown mechanics and unsupported
content explicit; deferral is not acceptance or permission to invent behavior.

Historical plans/reports retain their evidence, approvals and failures. Existing
implemented contracts still apply; no original-runtime, publication, dependency
change or new product-implementation approval is inferred. See
[work-status history](handoffs/2026-11-11-work-status-history.md) for the administrative history and
[environment usage](combat-environments.md) for the implemented API.
<!-- VERBATIM BODY END -->
