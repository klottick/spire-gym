use std::{collections::{BTreeMap, BTreeSet, VecDeque}, fmt};
use super::content::*;
use super::rng::{RngError, StreamState};
use crate::content::EnemyId;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CardHandle(String);

impl CardHandle {
    pub fn parse(text: &str) -> Result<Self, InputError> {
        let digits = text.strip_prefix('-').unwrap_or(text).as_bytes();
        if text != "0" && (digits.is_empty() || !(b'1'..=b'9').contains(&digits[0])
            || !digits.iter().all(u8::is_ascii_digit)) {
            return Err(InputError::Invariant("card handle must be canonical signed decimal".into()));
        }
        Ok(Self(text.into()))
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

/// Card identities a full-runtime combat may issue in total: the entry deck and every identity issued since, never
/// reused (spire-k79). The original assigns each card a random UUID and has no cap; this typed bound only keeps memory
/// and the u16 public-knowledge counters (`knowledge.rs`, at most 65,534 classes or copies) far out of reach.
pub(crate) const ISSUED_COMBAT_CARDS_LIMIT: u32 = 32_767;

/// The issued card identities of one combat (spire-k79). The handle set is private and only grows through [`insert`]
/// or is rebuilt whole through `FromIterator`/`From`, so the numeric maximum the allocator reads is always exactly
/// `max(parse::<u64>(handle))` over the set: next = max + 1 in O(1), as the original O(n) scan returned. Equality and
/// Debug see only the handle set. `issue_limit` is a transient entry-phase limit (a standalone Standard opening issues at
/// most 999), not combat state: it is excluded from equality and Debug.
///
/// [`insert`]: IssuedCards::insert
#[derive(Clone)]
pub(crate) struct IssuedCards {
    handles: BTreeSet<CardHandle>,
    numeric_max: Option<u64>,
    non_numeric: usize,
    issue_limit: u32,
}

impl Default for IssuedCards {
    fn default() -> Self {
        Self { handles: BTreeSet::new(), numeric_max: None, non_numeric: 0, issue_limit: ISSUED_COMBAT_CARDS_LIMIT }
    }
}

impl IssuedCards {
    fn record(&mut self, numeric: Option<u64>) {
        match numeric {
            Some(value) => self.numeric_max = Some(self.numeric_max.map_or(value, |max| max.max(value))),
            None => self.non_numeric += 1,
        }
    }

    /// Issue `handle`; the derived maximum moves only when the handle is new.
    pub(crate) fn insert(&mut self, handle: CardHandle) -> bool {
        let numeric = handle.as_str().parse::<u64>().ok();
        let inserted = self.handles.insert(handle);
        if inserted { self.record(numeric); }
        inserted
    }

    /// The next numeric identity: the existing allocator's typed results (a non-numeric issued id is an Invariant, an
    /// id above `u64::MAX` the `combat_card_identity` bound).
    pub(in crate::combat) fn next_numeric(&self) -> Result<u64, InputError> {
        if self.non_numeric > 0 {
            return Err(InputError::Invariant("issued full card id is not unsigned numeric".into()));
        }
        let maximum = self.numeric_max.unwrap_or(0);
        maximum.checked_add(1).ok_or_else(|| InputError::Bound(EngineBound::new(
            "combat_card_identity", i128::from(u64::MAX), i128::from(maximum) + 1,
        )))
    }

    pub(in crate::combat) fn issue_limit(&self) -> u32 { self.issue_limit }

    /// Only the native entry sets this: the opening limit on entry, then [`ISSUED_COMBAT_CARDS_LIMIT`] at the opening
    /// boundary.
    pub(in crate::combat) fn set_issue_limit(&mut self, limit: u32) {
        debug_assert!((1..=ISSUED_COMBAT_CARDS_LIMIT).contains(&limit));
        self.issue_limit = limit;
    }

    #[cfg(test)]
    pub(crate) fn remove(&mut self, handle: &CardHandle) -> bool {
        let removed = self.handles.contains(handle);
        if removed { self.rebuild_without(handle); }
        removed
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) { *self = Self { issue_limit: self.issue_limit, ..Self::default() }; }

    #[cfg(test)]
    fn rebuild_without(&mut self, handle: &CardHandle) {
        let limit = self.issue_limit;
        *self = self.handles.iter().filter(|h| *h != handle).cloned().collect();
        self.issue_limit = limit;
    }

    /// Test oracle: the pre-k79 allocator's O(n) parse-all scan.
    #[cfg(test)]
    pub(crate) fn next_numeric_by_scan(&self) -> Result<u64, InputError> {
        let mut maximum = 0_u64;
        for handle in &self.handles {
            let issued = handle.as_str().parse::<u64>()
                .map_err(|_| InputError::Invariant("issued full card id is not unsigned numeric".into()))?;
            maximum = maximum.max(issued);
        }
        maximum.checked_add(1).ok_or_else(|| InputError::Bound(EngineBound::new(
            "combat_card_identity", i128::from(u64::MAX), i128::from(maximum) + 1,
        )))
    }

    #[cfg(test)]
    pub(crate) fn rebuilds() -> usize { ISSUED_REBUILDS.with(std::cell::Cell::get) }
}

#[cfg(test)]
thread_local! { static ISSUED_REBUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

impl std::ops::Deref for IssuedCards {
    type Target = BTreeSet<CardHandle>;
    fn deref(&self) -> &Self::Target { &self.handles }
}

impl<'a> IntoIterator for &'a IssuedCards {
    type Item = &'a CardHandle;
    type IntoIter = std::collections::btree_set::Iter<'a, CardHandle>;
    fn into_iter(self) -> Self::IntoIter { self.handles.iter() }
}

impl FromIterator<CardHandle> for IssuedCards {
    fn from_iter<I: IntoIterator<Item = CardHandle>>(iter: I) -> Self {
        #[cfg(test)]
        ISSUED_REBUILDS.with(|count| count.set(count.get() + 1));
        let mut issued = Self::default();
        for handle in iter { issued.insert(handle); }
        issued
    }
}

impl From<BTreeSet<CardHandle>> for IssuedCards {
    fn from(handles: BTreeSet<CardHandle>) -> Self { handles.into_iter().collect() }
}

impl<const N: usize> From<[CardHandle; N]> for IssuedCards {
    fn from(handles: [CardHandle; N]) -> Self { handles.into_iter().collect() }
}

/// The derived fields are a function of the handle set; `issue_limit` is deliberately excluded (entry-phase only).
impl PartialEq for IssuedCards {
    fn eq(&self, other: &Self) -> bool { self.handles == other.handles }
}
impl Eq for IssuedCards {}
impl PartialEq<BTreeSet<CardHandle>> for IssuedCards {
    fn eq(&self, other: &BTreeSet<CardHandle>) -> bool { self.handles == *other }
}
impl PartialEq<IssuedCards> for BTreeSet<CardHandle> {
    fn eq(&self, other: &IssuedCards) -> bool { *self == other.handles }
}

/// Debug prints exactly the handle set, keeping `State`'s Debug (and `snapshot::compare`) byte-identical.
impl fmt::Debug for IssuedCards {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.handles.fmt(f) }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EnemyHandle(String);

impl EnemyHandle {
    pub fn parse(text: &str) -> Result<Self, InputError> {
        if text.is_empty() || text == "player" {
            return Err(InputError::Invariant("empty or reserved enemy handle".into()));
        }
        Ok(Self(text.into()))
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardInstance { pub instance_id: CardHandle, pub card_id: CardKind, pub upgraded: bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerState { pub amount: i32, pub skip_first: bool, pub monster_source_grace: bool }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct CombustState { pub copies:u16 }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerEntry { pub id: PowerId, pub state: PowerState }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FullIntentId { Incantation, Attack, Chomp, Thrash, Bellow, Bite, Grow, SpitWeb,
    GremlinNobSkullBash, GremlinNobBullRush,
    AcidTackle, AcidSpit, AcidLick, AcidSplit,
    SpikeTackle, SpikeFlameTackle, SpikeLick, SpikeSplit,
    SlimeBossSticky, SlimeBossPrepSlam, SlimeBossSlam, SlimeBossSplit,
    HeartDebilitate, HeartBloodShots, HeartEcho, HeartBuff,
    Unknown(&'static str) }
impl FullIntentId {
    pub fn from_name(id: &'static str) -> Self { match id {
        "incantation" => Self::Incantation, "attack" => Self::Attack, "chomp" => Self::Chomp,
        "thrash" => Self::Thrash, "bellow" => Self::Bellow, "bite" => Self::Bite,
        "grow" => Self::Grow, "spit_web" => Self::SpitWeb,
        "skull_bash" => Self::GremlinNobSkullBash, "bull_rush" => Self::GremlinNobBullRush,
        "acid_tackle" => Self::AcidTackle, "acid_spit" => Self::AcidSpit,
        "acid_lick" => Self::AcidLick, "acid_split" => Self::AcidSplit,
        "spike_tackle" => Self::SpikeTackle, "spike_flame_tackle" => Self::SpikeFlameTackle,
        "spike_lick" => Self::SpikeLick, "spike_split" => Self::SpikeSplit,
        "sticky" => Self::SlimeBossSticky, "prep_slam" => Self::SlimeBossPrepSlam,
        "slam" => Self::SlimeBossSlam, "split" => Self::SlimeBossSplit,
        "heart_debilitate"=>Self::HeartDebilitate,"heart_blood_shots"=>Self::HeartBloodShots,"heart_echo"=>Self::HeartEcho,"heart_buff"=>Self::HeartBuff,
        _ => Self::Unknown(id),
    } }
    pub const fn as_str(self) -> &'static str { match self {
    Self::Incantation => "incantation", Self::Attack => "attack", Self::Chomp => "chomp",
    Self::Thrash => "thrash", Self::Bellow => "bellow", Self::Bite => "bite",
        Self::Grow => "grow", Self::SpitWeb => "spit_web",
        Self::GremlinNobSkullBash => "skull_bash", Self::GremlinNobBullRush => "bull_rush",
        Self::AcidTackle => "acid_tackle", Self::AcidSpit => "acid_spit",
        Self::AcidLick => "acid_lick", Self::AcidSplit => "acid_split",
        Self::SpikeTackle => "spike_tackle", Self::SpikeFlameTackle => "spike_flame_tackle",
        Self::SpikeLick => "spike_lick", Self::SpikeSplit => "spike_split",
        Self::SlimeBossSticky => "sticky", Self::SlimeBossPrepSlam => "prep_slam",
        Self::SlimeBossSlam => "slam", Self::SlimeBossSplit => "split",
        Self::HeartDebilitate=>"heart_debilitate",Self::HeartBloodShots=>"heart_blood_shots",Self::HeartEcho=>"heart_echo",Self::HeartBuff=>"heart_buff",
        Self::Unknown(id) => id,
    } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FullPowerId(pub &'static str);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FullPowerEntry { pub id: FullPowerId, pub state: PowerState }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActorEnemyId { Legacy(EnemyKind), Full(EnemyId) }
impl ActorEnemyId {
    pub fn legacy(&self) -> Option<EnemyKind> { if let Self::Legacy(id) = self { Some(*id) } else { None } }
    pub fn as_str(&self) -> &'static str { match self { Self::Legacy(id) => id.as_str(), Self::Full(id) => id.as_str() } }
}
impl PartialEq<EnemyKind> for ActorEnemyId { fn eq(&self, other: &EnemyKind) -> bool { self.legacy() == Some(*other) } }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActorIntentId { Legacy(MoveId), Full(FullIntentId) }
impl ActorIntentId {
    pub fn legacy(&self) -> Option<MoveId> { if let Self::Legacy(id) = self { Some(*id) } else { None } }
    pub fn as_str(&self) -> &'static str { match self { Self::Legacy(id) => id.as_str(), Self::Full(id) => id.as_str() } }
}
impl PartialEq<MoveId> for ActorIntentId { fn eq(&self, other: &MoveId) -> bool { self.legacy() == Some(*other) } }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub hp: i32, pub max_hp: i32, pub block: i32, pub energy: i32,
    pub max_energy: i32, pub draw_per_turn: i32, pub powers: Vec<PowerEntry>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemySetup {
    pub instance_id: EnemyHandle, pub enemy_id: EnemyKind, pub hp: i32, pub max_hp: i32,
    pub block: i32, pub powers: Vec<PowerEntry>, pub intent_id: MoveId, pub move_history: Vec<MoveId>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piles {
    pub hand: Vec<CardInstance>, pub draw: Vec<CardInstance>,
    pub discard: Vec<CardInstance>, pub exhaust: Vec<CardInstance>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum OwnedCard { Legacy(CardInstance), Full(super::card_state::LiveCard) }

impl OwnedCard {
    pub(super) fn handle(&self) -> CardHandle {
        match self {
            Self::Legacy(card) => card.instance_id.clone(),
            Self::Full(card) => super::card_state::handle(card.instance),
        }
    }
    pub(super) fn legacy(&self) -> Option<&CardInstance> {
        if let Self::Legacy(card) = self { Some(card) } else { None }
    }
    pub(super) fn full(&self) -> Option<&super::card_state::LiveCard> {
        if let Self::Full(card) = self { Some(card) } else { None }
    }
    pub(super) fn full_mut(&mut self) -> Option<&mut super::card_state::LiveCard> {
        if let Self::Full(card) = self { Some(card) } else { None }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct OwnedPiles {
    pub hand: Vec<OwnedCard>, pub draw: Vec<OwnedCard>,
    pub discard: Vec<OwnedCard>, pub exhaust: Vec<OwnedCard>,
}
impl OwnedPiles {
    pub(super) fn from_legacy(piles: &Piles) -> Self {
        let wrap = |pile: &[CardInstance]| pile.iter().cloned().map(OwnedCard::Legacy).collect();
        Self { hand: wrap(&piles.hand), draw: wrap(&piles.draw),
            discard: wrap(&piles.discard), exhaust: wrap(&piles.exhaust) }
    }
    pub(super) fn legacy_projection(&self) -> Option<Piles> {
        let project = |pile: &[OwnedCard]| pile.iter().map(|card| card.legacy().cloned()).collect::<Option<Vec<_>>>();
        Some(Piles { hand: project(&self.hand)?, draw: project(&self.draw)?,
            discard: project(&self.discard)?, exhaust: project(&self.exhaust)? })
    }
    pub(super) fn all<'a>(&'a self, in_play: Option<&'a OwnedCard>) -> impl Iterator<Item=&'a OwnedCard> {
        self.hand.iter().chain(&self.draw).chain(&self.discard).chain(&self.exhaust).chain(in_play)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatRng {
    pub contract_id: String, pub shuffle: StreamState, pub enemy_ai: StreamState,
    pub enemy_instance_id: EnemyHandle,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    pub encounter_id: EnemyKind, pub player: PlayerState, pub enemies: Vec<EnemySetup>,
    pub piles: Piles, pub rng: CombatRng,
}

/// M40c: the public inputs of an actor's opening roll (pre-roll memory and context), recorded at entry under hidden
/// intents; `rolled` is false for a fixed opening (the Heart). Never read by rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningRoll { pub(crate) memory: super::enemies::EnemyMemory, pub(crate) context: super::enemies::act2::EnemyRollContext, pub(crate) constricted: Option<bool>, pub(crate) rolled: bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FullEnemySetup {
    pub initial_memory:Option<super::enemies::EnemyMemory>,
    /// M40c: the opening roll's public inputs (setup only; `None` in hand-built entries, which then have no record).
    pub opening:Option<OpeningRoll>,
    pub instance_id: EnemyHandle, pub enemy_id: EnemyId, pub ascension: u8,
    pub profile: super::enemies::EnemyProfile, pub hp: i32, pub max_hp: i32,
    pub block: i32, pub intent: FullIntentId, pub powers: Vec<FullPowerEntry>, pub ai_rng: StreamState,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FullCombatSetup {
    pub player: PlayerState, pub player_powers: Vec<FullPowerEntry>,
    pub character: crate::content::Character, pub card_rng: StreamState,
    pub shuffle_rng: StreamState, pub enemies: Vec<FullEnemySetup>,
    /// Per-actor selected bases produced by encounter setup, keyed by ordered formation slot and intent.
    pub enemy_damage_bases: BTreeMap<(u32, FullIntentId), i32>,
}
/// Full entry has typed actors/streams and never needs placeholder legacy rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatEntry { pub setup: FullCombatSetup, pub opening_draw: usize, pub cards: Vec<super::card_state::LiveCard> }
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct PermanentCardGain{pub ordinal:u64,pub id:crate::content::CardId,pub upgrades:u32}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageEntry { pub base: i32, pub output: i32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorLife { Active, Replaced, Escaped, HalfDead }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlayerFacing { Left, Right }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EncounterSide { Left, Right }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemyState {
    pub instance_id: EnemyHandle, pub enemy_id: ActorEnemyId, pub hp: i32, pub max_hp: i32,
    pub block: i32, pub powers: Vec<PowerEntry>, pub full_powers: Vec<FullPowerEntry>,
    pub intent_id: ActorIntentId, pub move_history: Vec<ActorIntentId>,
    pub selected_move: ActorIntentId, pub damage_entries: BTreeMap<MoveId, DamageEntry>,
    pub full_damage_entries: BTreeMap<FullIntentId, DamageEntry>, pub full_ai_rng: Option<StreamState>,
    pub full_memory: Option<super::enemies::EnemyMemory>,
    pub intent_damage: Option<i32>,
    pub life: ActorLife,
}
/// One all-enemy targeting rule (source-check-damage-all-enemies-v1): the generic all-enemy action
/// skips every monster that is dying, half-dead or escaped. Active with HP is exactly what damage
/// admission accepts, so a producer that selects by this never queues a hit admission rejects.
impl EnemyState { pub(crate) fn targetable(&self)->bool{self.life==ActorLife::Active&&self.hp>0} }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemyReplacementDiagnostics {
    pub parent: EnemyHandle,
    pub next_child: usize,
    pub prepared_children: Vec<EnemyHandle>,
    pub latest_child_cursor: Option<u128>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SpawnRequest {pub summoner:EnemyHandle,pub slot:u8,pub species:EnemyId}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct EnemySpawnDiagnostics {pub request:SpawnRequest,pub ordinal:u64,pub prepared_child:Option<EnemyHandle>,pub constructor_cursor:u128,pub latest_child_cursor:u128}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Decision, Selection, PlayerAction, EnemyTurn, RoundEnd, PlayerStart, Terminal }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Victory, Death, Escaped }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionStatus { Decision, Selection, Terminal, Fault }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind { Unsupported, Invariant, EffectGuard, RngExhausted, Bound(EngineBound) }

/// Public-safe diagnostics for an attempted gameplay value outside an engine limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineBound {
    pub counter: &'static str,
    pub limit: i128,
    pub attempted: i128,
    pub power_id: Option<&'static str>,
}
impl EngineBound {
    pub const fn new(counter: &'static str, limit: i128, attempted: i128) -> Self {
        Self { counter, limit, attempted, power_id: None }
    }
}
impl std::fmt::Display for EngineBound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} attempted {} (limit {})", self.counter, self.attempted, self.limit)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaultRecord { pub kind: FaultKind, pub message: String, pub resolved_effects: u32 }
/// Lossless native diagnostics attached to the shared run fault boundary.
/// Contains only attempted/queued work, never private RNG stream state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatFault {
    pub record: FaultRecord,
    pub current: Option<Effect>,
    pub pending: VecDeque<Effect>,
    pub attempted_action: Option<super::CombatAction>,
    pub selection: Option<PendingSelection>,
    pub replacement_progress: Option<EnemyReplacementDiagnostics>,
    pub spawn_progress:Option<EnemySpawnDiagnostics>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError { Invariant(String), Unsupported(String), Bound(EngineBound) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectError { Invalid(InputError), Random(RngError) }

impl InputError {
    pub(super) fn retain_bound(error: crate::run::RunError, fallback: impl FnOnce(crate::run::RunError) -> Self) -> Self {
        match error {
            crate::run::RunError::Bound(bound) => Self::Bound(bound),
            other => fallback(other),
        }
    }

    pub(crate) fn bound(counter: &'static str, limit: i128, attempted: i128) -> Self {
        Self::Bound(EngineBound::new(counter, limit, attempted))
    }
}
impl From<InputError> for EffectError {
    fn from(error: InputError) -> Self { Self::Invalid(error) }
}

impl From<RngError> for EffectError {
    fn from(error: RngError) -> Self { Self::Random(error) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepError { InvalidAction, NotReady, Terminal, Faulted }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError { NotReady, Faulted }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreError { Compatibility, Faulted, Invalid(InputError) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action { PlayCard { card_instance_id: CardHandle, target_id: Option<EnemyHandle> }, EndTurn }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transition { pub status: TransitionStatus }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Actor { Player, Enemy(EnemyHandle) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source { None, Card(CardHandle), Potion{slot:usize,id:crate::content::PotionId}, Actor(Actor), Relic(crate::content::RelicId) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DamagePayload {
    Fixed(i32), Orb(i32),
    /// Player-owned THORNS damage; distinct from NORMAL attack damage and HP_LOSS.
    Thorns(i32),
    /// HP_LOSS bypasses Block and NORMAL-only modifiers/triggers.
    HpLoss(i32),
    /// A source-owned Poison tick, committed by the same HP_LOSS damage path.
    /// Amount is captured when the live owner-start hook queues this work.
    PoisonTickHpLoss { owner: EnemyHandle, amount: i32 },
    EnemyMove(MoveId), FullEnemyMove(FullIntentId),
    CorpseExplosion { owner:EnemyHandle, amount:i32 },
}
/// Typed item-owned work that must select a live target only when its queued
/// action is dispatched by the shared combat resolver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PotionEffect {
    UpgradeHand,
    RandomizeHandCosts,
    GamblersBrewSelectDiscard,
    LiquidMemories { requested: u8 },
    LiquidMemoriesRetrieve { card: CardHandle },
    /// The burst captures the player's energy once, when the potion queues all of
    /// its top-card actions; every autoplayed X card in it uses that value.
    DistilledChaosTopCard { target: Option<EnemyHandle>, energy_on_use: i32 },
    DistilledChaosQueuedChild { child: CardHandle, target: Option<EnemyHandle>, energy_on_use: i32, cancelled: bool },
    DuplicationRepeat { child: CardHandle, target: Option<Actor>, energy_on_use: i32, cancelled: bool },
    EntropicBrew { character: crate::content::Character, count: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SilentItemEffect {
    SpecimenPoisonTransfer { callback_owner: EnemyHandle, amount: i32 },
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum RelicEffect {
    UpgradeRandomHandCard,
    CapEnemyHp { percent:i32 },
    SetRandomHandCardCostZeroThisTurn,
    RemovePlayerDebuffs,
    GamblingChipSelect,
    RetainHand,
    /// Red Skull's queued battle-start check: it reads HP when it resolves.
    RedSkullCheck,
}
/// Detached result from the single shared damage commit, not a second calculator.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct DamageResult {pub source:Source,pub target:Actor,pub normal:bool,pub hp_loss:bool,pub thorns:bool,pub attempted:i32,pub blocked:i32,pub hp_lost:i32,pub hp_after:i32}
impl DamageResult {pub(in crate::combat) fn last_damage_taken(&self)->i32{self.hp_lost}}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect { pub source: Source, pub target: Option<Actor>, pub kind: EffectKind }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectKind {
    DeferredBound(EngineBound),
    OpeningHand {count:usize},
    Watcher(super::cards::watcher::WatcherEffect),
    Defect(super::cards::DefectEffect),
    Thief(super::enemies::act1::thieves::ThiefEffect),
    ShelledArmorBreak,
    Damage(DamagePayload), GainBlock(i32), Heal(i32), IncreaseMaxHpThenHeal(i32), NeowsLament, ApplyPower { id: PowerId, amount: i32 },
    ReducePower { id: PowerId, amount: i32 }, RemovePower(PowerId),
    ApplyFullPower { id: FullPowerId, amount: i32 }, ReduceFullPower { id: FullPowerId, amount: i32 }, RemoveFullPower(FullPowerId),
    FinishCard, Decision, JuggernautRandomDamage(i32), SilentItem(SilentItemEffect),
    Terminal(Outcome), Draw(i32), Recycle, DiscardHand,
    DrawOne, AfterCardDrawn { card:CardHandle },
    GainEnergy(i32),LoseEnergy(i32),
    /// The manual-discard relic callback, tagged by the producer that moved the card.
    ManualDiscardCallback { origin:ManualDiscardOrigin },
    CreateCard { id: crate::content::CardId, destination: super::command::CardDestination, upgrades: u32 },
    CopyCard { source: CardHandle, destination: super::command::CardDestination },
    ExhaustHandCard { instance: super::CardInstanceId },
    ExhaustBatchStart { filter: ExhaustBatchFilter, random: bool, finish: ExhaustBatchFinish },
    ExhaustBatchContinue(ExhaustBatch),
    SelectCard { candidates: Vec<CardHandle>, empty: super::selection::EmptySelection },
    SelectCards { candidates: Vec<CardHandle>, required: usize,
        disposition: super::selection::SelectionDisposition, empty: super::selection::EmptySelection },
    /// Capture the current hand only when this queued effect executes (after preceding draws).
    SelectHandCardsAfterDraw { required: usize,
        disposition: super::selection::SelectionDisposition, empty: super::selection::EmptySelection },
    SelectNightmareCard,
    NightmareCopy { owner: CardHandle, installation_id: u64 },
    OpenRetainSelection { limit:i32 },
    Hook(super::hooks::Hook), EndPlayerTurn, MonsterStart,
    EnemyMove, RollMove, EndRound, StartNextPlayer,
    Character(super::characters::CharacterEffect),
    ShieldBashFocus,
    CardContinuation(super::cards::DefectContinuation),
    Ironclad(super::cards::IroncladEffect),
    ReplaceEnemy { parent: EnemyHandle, children: Vec<EnemyId> },
    GuardianChange(super::enemies::GuardianEffect),
    HexaghostBurn(super::enemies::HexaghostEffect),
    GroundByrd,
    SpawnEnemy(SpawnRequest), CompleteSpawn,
    RallyGremlins { remaining:u8 }, ProtectGremlin, SetEnemyMove { intent:FullIntentId }, EscapeEnemy,
    BookStab { remaining:u32 },
    ChampCleanse,
    CollectorSuicide,
    AutomatonSuicide,
    ShapeSuicide,ShapeDamageComplete,
    PoisonTickComplete,
    RevivalHeal(i32),DarklingCollapse,DarklingRevive,DarklingsDefeat,
    TransientFade,MawNom{remaining:u32},
    ObtainParasite,ResetMalleable,
    ReptomancerSuicide,
    AwakenedCollapse,AwakenedRebirth,AwakenedCanLose,
    TimeWarpEndTurn,TimeEaterCleanse,
    CaptureStasis { orb:EnemyHandle }, ReleaseStasis { orb:EnemyHandle }, CorruptHeartBuff,
    Catalyst,
    Silent(super::cards::SilentEffect),
    Colorless(super::cards::ColorlessEffect),
    ShuffleDraw,
    Potion(PotionEffect),
    Relic(RelicEffect),
    CardOffer { cards:Vec<crate::content::CardId>,optional:bool,copies:u8,zero_cost:bool },
    SmokeEscape,
    Alchemize { proposal:Option<crate::content::PotionId> },
    Generate(super::GenerationWork),
    DeliverCardOffer { id:crate::content::CardId,copies:u8,next:u8,zero_cost:bool },
    ObtainPotion { id: crate::content::PotionId },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKnowledge { pub revealed_order: Vec<CardHandle>,pub known_draw:Vec<CardHandle>,pub known_draw_bottom:Vec<CardHandle> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSelection { pub parent: super::selection::SelectionParent, pub source_zone:super::selection::SelectionSourceZone, pub resume:SelectionResume, pub candidates: Vec<CardHandle>,
    pub operation: super::selection::SelectionOperation,
    pub selected: Vec<CardHandle>, pub minimum:usize,pub maximum:usize,
    pub disposition: super::selection::SelectionDisposition, pub empty: super::selection::EmptySelection }

/// Which producer committed a manual discard: a confirmed selection's selected
/// card, or a card/power effect that discards directly.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ManualDiscardOrigin { SelectionCommit, Direct }

/// Resolver checkpoints that run once per resolution and were already spent
/// by the resolution a selection interrupted.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct ResolveMarks { pub hand_emptied:bool }

/// The continuation any selection suspends. It is recorded when the selection
/// opens, validators check ownership through it, and every commit restores it.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SelectionResume {
    /// The interrupted phase; never `Selection` or `Terminal`.
    pub phase:Phase,
    /// The card in play when the selection opened.
    pub in_play:Option<CardHandle>,
    /// The top play frame (autoplay child and its card or potion owner).
    pub(in crate::combat) frame:Option<(CardHandle,PlayFrameParentOwner)>,
    pub marks:ResolveMarks,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct TemporaryRetain { pub turn:u32,pub cards:BTreeSet<CardHandle> }

/// One independent Nightmare installation owns an immutable template and its
/// remaining generated-copy cursor. The template is a value, not a card owner.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct NightmareTemplateOwner {
    pub installation_id:u64, pub owner:CardHandle, pub delivery_turn:u32, pub delivered:u8,
    pub template:super::card_state::LiveCard,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum FinishDisposition { Natural, Exhaust, Purge }

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ExhaustBatchFilter { NonAttack, AllHand }
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum ExhaustBatchFinish {
    BlockPerExhaust(i32),
    DamagePerExhaust{target:Actor,damage:i32},
    DamageAfterBatch{target:Actor,damage:i32},
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ExhaustBatch {
    pub owner:CardHandle,pub filter:ExhaustBatchFilter,pub candidates:Vec<CardHandle>,pub random:bool,pub remaining:u8,
    pub committed:u32,pub finish:ExhaustBatchFinish,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct PlayContext {pub card:CardHandle,pub target:Option<Actor>,pub energy_on_use:i32,pub paid:i32,pub disposition:FinishDisposition}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) enum PlayFrameParentOwner { Card(CardHandle), Potion { slot:usize,id:crate::content::PotionId } }

#[derive(Clone,PartialEq,Eq)]
pub(super) struct PlayFrame { pub parent_owner:PlayFrameParentOwner,pub child:CardHandle,pub target:Option<Actor>,pub resume_phase:Phase,pub captured_energy:i32,pub paid:i32,pub disposition:FinishDisposition }

impl fmt::Debug for PlayFrame {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {
        let mut debug=f.debug_struct("PlayFrame");
        match &self.parent_owner {
            PlayFrameParentOwner::Card(handle)=>debug.field("parent_handle",handle),
            PlayFrameParentOwner::Potion{..}=>debug.field("parent_handle",&self.parent_owner),
        };
        debug.field("child",&self.child).field("target",&self.target).field("resume_phase",&self.resume_phase)
            .field("captured_energy",&self.captured_energy).field("paid",&self.paid)
            .field("disposition",&self.disposition).finish()
    }
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct BombTimer { pub id:u64,pub owner:CardHandle,pub remaining:u8,pub damage:i32 }

#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct ColorlessState { pub panache_remaining:Option<u8>,pub bombs:Vec<BombTimer>,pub next_bomb_id:u64 }
impl Default for ColorlessState {
    fn default()->Self{Self{panache_remaining:None,bombs:vec![],next_bomb_id:1}}
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct State {
    pub content_id: String, pub phase: Phase, pub turn: u32, pub player: PlayerState,
    pub enemies: Vec<EnemyState>, pub piles: OwnedPiles, pub card_ids_issued: IssuedCards,
    pub rng: CombatRng, pub pending: VecDeque<Effect>, pub current: Option<Effect>,
    pub in_play: Option<OwnedCard>, pub resolved_effects: u32, pub public: PublicKnowledge,
    pub outcome: Option<Outcome>, pub fault: Option<FaultRecord>,
    pub hp_before_healing: Option<i32>, pub hp_after_cleanup: Option<i32>,
    pub full_runtime: bool,
    /// The one combat-level ascension (M29): every enemy value and selection reads it.
    pub ascension: u8,
    pub pending_selection: Option<PendingSelection>,
    pub temporary_retain: Option<TemporaryRetain>,
    pub nightmare_templates: Vec<NightmareTemplateOwner>,
    pub next_nightmare_installation_id:u64,
    pub hook_events: Vec<super::hooks::HookEvent>,
    pub attempted_action: Option<super::CombatAction>,
    pub fault_selection: Option<PendingSelection>,
    pub player_full_powers: Vec<FullPowerEntry>,
    pub character: super::characters::CharacterState,
    pub card_rng: Option<StreamState>,
    pub item_context: Option<crate::items::CombatItemContext>,
    pub replacement_progress: Option<super::enemies::ReplacementProgress>,
    pub actor_slots:BTreeMap<EnemyHandle,u8>,
    pub facing:Option<PlayerFacing>,
    pub spawn_ordinals:BTreeMap<EnemyHandle,u64>,
    pub spawn_progress:Option<super::enemies::act2::spawn::SpawnProgress>,
    pub stasis:BTreeMap<EnemyHandle,OwnedCard>,
    pub permanent_gains:Vec<PermanentCardGain>,pub next_permanent_gain:u64,
    pub played_powers:Vec<OwnedCard>,
    pub played_card_types:Vec<crate::content::CardType>,
    pub inactive_cards:Vec<OwnedCard>,
    pub play_frames:Vec<PlayFrame>,
    pub play_context:Option<PlayContext>,
    pub queued_autoplay:BTreeMap<CardHandle,OwnedCard>,
    pub pending_time_warp:Option<EnemyHandle>,
    pub extra_turn_pending:bool,
    pub damage_events_this_combat:u32,
    pub silent:super::cards::SilentState,
    /// Combust stacks are counted independently of the summed damage amount.
    pub combust:Option<CombustState>,
    pub thief_gold:Option<super::enemies::act1::thieves::ThiefGoldState>,
    pub colorless:ColorlessState,
    pub defect:super::cards::DefectState,
    pub watcher:super::cards::watcher::WatcherState,
    /// M34s-a public knowledge (design §4.5); never read by rules and not part of the established Debug output.
    pub knowledge:super::knowledge::KnowledgeTracker,
    /// M40a: repeat children (Double Tap, Duplication, Burst, Amplify, Echo Form, Necronomicon) whose copied enemy target is
    /// the player's own choice (the play they copy was a hand play, so its target is a public action). Written only by
    /// `allocate_repeat`; a nested play or queued repeat holding an enemy target is a public root only if its child is here.
    /// Fail closed: every random-target child (Havoc, Mayhem, Distilled Chaos, Omniscience) is absent. Not part of Debug.
    pub public_target_plays:BTreeSet<CardHandle>,
}

// Keep established Combat Debug output byte-for-byte when this new owner is
// empty. Its details appear only while a colorless power owns live work.
impl std::fmt::Debug for State {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        let mut debug=f.debug_struct("State");
        debug.field("content_id",&self.content_id).field("phase",&self.phase).field("turn",&self.turn)
            .field("player",&self.player).field("enemies",&self.enemies).field("piles",&self.piles)
            .field("card_ids_issued",&self.card_ids_issued).field("rng",&self.rng).field("pending",&self.pending)
            .field("current",&self.current).field("in_play",&self.in_play).field("resolved_effects",&self.resolved_effects)
            .field("public",&self.public).field("outcome",&self.outcome).field("fault",&self.fault)
            .field("hp_before_healing",&self.hp_before_healing).field("hp_after_cleanup",&self.hp_after_cleanup)
            .field("full_runtime",&self.full_runtime).field("ascension",&self.ascension).field("pending_selection",&self.pending_selection)
            .field("temporary_retain",&self.temporary_retain).field("nightmare_templates",&self.nightmare_templates)
            .field("next_nightmare_installation_id",&self.next_nightmare_installation_id).field("hook_events",&self.hook_events)
            .field("attempted_action",&self.attempted_action).field("fault_selection",&self.fault_selection)
            .field("player_full_powers",&self.player_full_powers).field("character",&self.character)
            .field("card_rng",&self.card_rng).field("item_context",&self.item_context)
            .field("replacement_progress",&self.replacement_progress).field("actor_slots",&self.actor_slots)
            .field("facing",&self.facing).field("spawn_ordinals",&self.spawn_ordinals).field("spawn_progress",&self.spawn_progress)
            .field("stasis",&self.stasis).field("permanent_gains",&self.permanent_gains)
            .field("next_permanent_gain",&self.next_permanent_gain).field("played_powers",&self.played_powers)
            .field("inactive_cards",&self.inactive_cards).field("play_frames",&self.play_frames)
            .field("play_context",&self.play_context).field("queued_autoplay",&self.queued_autoplay)
            .field("pending_time_warp",&self.pending_time_warp).field("damage_events_this_combat",&self.damage_events_this_combat)
            .field("combust",&self.combust).field("thief_gold",&self.thief_gold);
        if self.extra_turn_pending{debug.field("extra_turn_pending",&true);}
        if self.silent.history_enabled||self.silent.source_character.is_some()||self.silent.card_offer.is_some()||self.silent.smoked||self.silent.retain_block_next_start{debug.field("silent",&self.silent);}
        if self.colorless!=ColorlessState::default(){debug.field("colorless",&self.colorless);}
        if self.defect!=super::cards::DefectState::default(){debug.field("defect",&self.defect);}
        if self.watcher!=super::cards::watcher::WatcherState::default(){debug.field("watcher",&self.watcher);}
        if !self.played_card_types.is_empty(){debug.field("played_card_types",&self.played_card_types);}
        debug.finish()
    }
}

pub(super) fn mark_fault(state: &mut State, kind: FaultKind, message: String) {
    if state.fault.is_none() {
        state.fault = Some(FaultRecord { kind, message, resolved_effects: state.resolved_effects });
    }
}
