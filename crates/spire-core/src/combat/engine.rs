use std::collections::{BTreeMap, BTreeSet, VecDeque};
use super::*;
use super::model::{OwnedCard, OwnedPiles, State};
use super::rng::{Domain, RNG_CONTRACT_ID};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combat { pub(super) state: State, pub(super) legacy_cache: Piles }

/// Preserve post-mutation combat state when startup hooks or validation fail.
#[derive(Clone, PartialEq, Eq)]
pub enum CombatEntryFailure {
    Rejected(crate::run::RunError),
    Faulted { combat: Box<Combat>, fault: crate::run::RunFault },
}

impl std::fmt::Debug for CombatEntryFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(error) => f.debug_tuple("Rejected").field(error).finish(),
            Self::Faulted { fault, .. } => f.debug_struct("Faulted").field("fault", fault).finish_non_exhaustive(),
        }
    }
}

fn require(ok: bool, message: &str) -> Result<(), InputError> {
    if ok { Ok(()) } else { Err(InputError::Invariant(message.into())) }
}

fn enemy_bounds(kind: EnemyKind) -> std::ops::RangeInclusive<i32> {
    match kind { EnemyKind::Cultist => 48..=54, EnemyKind::JawWorm => 40..=44 }
}

fn first_move(kind: EnemyKind) -> MoveId {
    match kind { EnemyKind::Cultist => MoveId::Incantation, EnemyKind::JawWorm => MoveId::Chomp }
}

pub(super) fn supports_move_for_turn(kind: EnemyKind, id: MoveId) -> bool {
    match kind {
        EnemyKind::Cultist => matches!(id, MoveId::Incantation | MoveId::Attack),
        EnemyKind::JawWorm => matches!(id, MoveId::Chomp | MoveId::Thrash | MoveId::Bellow),
    }
}

fn base_damage(kind: EnemyKind) -> BTreeMap<MoveId, DamageEntry> {
    let entries = match kind {
        EnemyKind::Cultist => vec![(MoveId::Attack, 6)],
        EnemyKind::JawWorm => vec![(MoveId::Chomp, 11), (MoveId::Thrash, 7)],
    };
    entries.into_iter().map(|(id, base)| (id, DamageEntry { base, output: base })).collect()
}

fn supported_full_damage(enemy: crate::content::EnemyId, ascension: u8) -> BTreeMap<super::FullIntentId, DamageEntry> {
    if matches!(enemy, crate::content::EnemyId::Unknown(_)) { return BTreeMap::new(); }
    super::enemies::damage_bases_at_ascension(enemy, ascension)
        .expect("validated full enemy has canonical damage bases")
        .into_iter().map(|(id, base)| (id, DamageEntry { base, output: base })).collect()
}

/// Whether a decision would publish an empty hand under complete items (the hand-emptied seam's site).
fn hand_emptied_applies(state:&State)->bool{
    state.full_runtime&&state.item_context.as_ref().is_some_and(|items|items.complete_items())
        &&state.phase==Phase::Decision&&state.player.hp>0&&state.piles.hand.is_empty()
}
/// The M27 hand-emptied seam's item work (Unceasing Top), dispatched with the state's facts. The engine runs it once per
/// resolve when a decision would publish an empty hand; M34s-c positions use it to reject a hand the seam would refill.
pub(super) fn hand_emptied_work(state:&mut State)->Option<Result<crate::items::RelicHookWork,super::InputError>>{
    if !hand_emptied_applies(state){return None}
    let mut facts=crate::items::dispatch::PhaseFacts::new(None,state.player.hp,state.player.max_hp,state.player.block);
    facts.hand_size=state.piles.hand.len();facts.draw_size=state.piles.draw.len();
    facts.discard_size=state.piles.discard.len();
    facts.no_draw=state.player_full_powers.iter().any(|power|power.id.0=="no_draw"&&power.state.amount>0);
    state.item_context.as_mut().map(|items|crate::items::dispatch::combat_phase(items,crate::items::dispatch::ItemPhase::HandEmptied,&facts))
}

pub(super) fn valid_full_powers(powers: &[super::FullPowerEntry]) -> bool {
    let mut ids = BTreeSet::new();
    powers.iter().all(|p| (if matches!(p.id.0, "strength" | "dexterity" | "focus") {
            (-999..=999).contains(&p.state.amount) && p.state.amount != 0
        } else if p.id.0=="mantra"{p.state.amount>=-1}
        else if p.id.0=="master_reality"{p.state.amount== -1}
        else if matches!(p.id.0,"devotion"|"foresight"|"nirvana"|"establishment"|"battle_hymn"|"mental_fortress"|"rushdown"){p.state.amount>0}
        else if p.id.0=="wraith_form"{p.state.amount<0}
        else if matches!(p.id.0,"next_turn_block"|"draw_card_next_turn"|"blur"|"choked"|"infinite_blades"|"after_image"|"a_thousand_cuts"|"envenom"|"phantasmal"|"double_damage"|"intangible_player"|"tools_of_the_trade"|"burst"){p.state.amount>0}
        // Qualified Heatsinks/Bias stacks retain positive int32 amounts;
        // their intensity is distinct from the clamped Focus owner above.
        else if matches!(p.id.0,"heatsinks"|"bias"|"buffer"|"repair"|"draw"|"hello_world"|"creative_ai"|"equilibrium"|"rebound"){p.state.amount>0}
        else if p.id.0=="mode_shift" {p.state.amount>0}
        else if p.id.0=="poison" {(1..=9_999).contains(&p.state.amount)}
        else if p.id.0=="slow" {p.state.amount>=0}
        else if p.id.0=="invincible" {(0..=300).contains(&p.state.amount)}
        else if p.id.0=="no_draw" {p.state.amount==1}
        else if p.id.0=="time_warp" {(0..12).contains(&p.state.amount)}
        else { (1..=999).contains(&p.state.amount) }) && ids.insert(p.id)
        && (!p.state.skip_first || matches!(p.id.0,"ritual"|"intangible"|"draw_reduction"))
        && (!p.state.monster_source_grace || matches!(p.id.0, "vulnerable" | "weak" | "frail")))
}

fn removing_power(state: &State, actor: &Actor, id: &str) -> bool {
    state.pending.front().is_some_and(|effect| effect.target.as_ref() == Some(actor)
        && match effect.kind {
            EffectKind::RemovePower(power) => power.as_str() == id,
            EffectKind::RemoveFullPower(power) => power.0 == id,
            _ => false,
        })
}

fn valid_runtime_full_powers(powers: &[FullPowerEntry], state: &State, actor: &Actor) -> bool {
    let actor_scope_ok=matches!(actor,Actor::Player)||powers.iter().all(|power|power.id.0!="combust");
    let mut seen = BTreeSet::new();
    // Night Terror does not stack: each Nightmare installs its own entry (ApplyPowerAction's
    // "Night Terror" exception), and each Bomb has a unique ID, so only those player entries repeat.
    actor_scope_ok&&powers.iter().all(|power| (matches!(power.id,super::powers::NIGHT_TERROR|super::powers::BOMB_TIMER)&&matches!(actor,Actor::Player)
        || seen.insert(power.id)) &&
        (valid_full_powers(std::slice::from_ref(power))
            || (power.id.0=="poison" && power.state.amount>0
                && !power.state.skip_first && !power.state.monster_source_grace)
            || (power.state.amount == 0 && removing_power(state, actor, power.id.0)
                && !power.state.skip_first && !power.state.monster_source_grace)))
}

fn validate_player(player: &PlayerState, full_runtime: bool) -> Result<(), InputError> {
    require((1..=999).contains(&player.max_hp) && (0..=player.max_hp).contains(&player.hp), "player HP bounds")?;
    let energy_limit = if full_runtime { 999 } else { player.max_energy };
    require((1..=999).contains(&player.max_energy) && (0..=energy_limit).contains(&player.energy), "player energy bounds")?;
    require((0..=999).contains(&player.block) && (full_runtime||(1..=10).contains(&player.draw_per_turn)), "block/draw bounds")
}

fn validate_rng(rng: &CombatRng, owner: &EnemyHandle, full: bool) -> Result<(), InputError> {
    require(rng.contract_id == RNG_CONTRACT_ID, "RNG contract")?;
    require(&rng.enemy_instance_id == owner, "RNG owner")?;
    let shuffle = rng.shuffle.id();
    let ai = rng.enemy_ai.id();
    let domains_ok = if full {
        shuffle.domain() == Domain::RunCombatShuffle && ai.domain() == Domain::RunCombatEnemyAi
    } else {
        shuffle.domain() == Domain::CombatShuffle && ai.domain() == Domain::CombatEnemyAi
    };
    require(domains_ok,
        "RNG domains")?;
    require(shuffle.scope().len() == 1 && ai.scope().len() == 2
        && shuffle.scope()[0] == ai.scope()[0], "RNG combat scope")
    // StreamId/StreamState constructors already enforce private identity/cursor bounds.
}

/// Legacy (non-full-runtime) combats and scenarios own at most 999 cards.
const LEGACY_CARD_LIMIT: usize = 999;

fn owned_cards<'a>(piles: &'a OwnedPiles, in_play: Option<&'a OwnedCard>) -> impl Iterator<Item = &'a OwnedCard> {
    piles.all(in_play)
}

/// Owned cards are unique and number 1..=`limit`: [`super::model::ISSUED_COMBAT_CARDS_LIMIT`] for a full-runtime combat
/// (spire-k79), 999 for legacy combats and scenarios.
fn validate_cards<'a>(piles: &'a OwnedPiles, in_play: Option<&'a OwnedCard>,held:impl Iterator<Item=&'a OwnedCard>,limit:usize) -> Result<BTreeSet<CardHandle>, InputError> {
    require(piles.hand.len() <= 10, "hand cap")?;
    let mut issued = BTreeSet::new();
    for card in owned_cards(piles, in_play).chain(held) {
        require(issued.insert(card.handle()), "duplicate card ownership")?;
    }
    require((1..=limit).contains(&issued.len()), "deck bounds")?;
    Ok(issued)
}

pub(super) fn validate_scenario(scenario: &Scenario) -> Result<(), InputError> {
    validate_scenario_mode(scenario, false)
}

pub(super) fn validate_scenario_mode(scenario: &Scenario, full: bool) -> Result<(), InputError> {
    let p = &scenario.player;
    validate_player(p, false)?;
    if full {
        require(p.hp > 0 && p.block == 0 && p.powers.is_empty(), "full-entry player setup")?;
        require(scenario.piles.hand.is_empty() && scenario.piles.draw.is_empty(), "full-entry cards supplied separately")?;
    } else {
        require(p.hp > 0 && p.energy == p.max_energy && p.block == 0 && p.powers.is_empty(), "first player decision")?;
    }
    require(if full { (1..=9).contains(&scenario.enemies.len()) } else { scenario.enemies.len() == 1 },
        if full { "full-entry enemy count" } else { "exactly one enemy" })?;
    require(scenario.piles.discard.is_empty() && scenario.piles.exhaust.is_empty(), "initial discard/exhaust")?;
    let mut enemy_ids = BTreeSet::new();
    for e in &scenario.enemies {
        require(enemy_ids.insert(&e.instance_id), "duplicate enemy identity")?;
        if !full { require(scenario.encounter_id == e.enemy_id, "encounter/enemy mismatch")?; }
        require(enemy_bounds(e.enemy_id).contains(&e.max_hp)
            && if full { (1..=e.max_hp).contains(&e.hp) } else { e.hp == e.max_hp }
            && e.block == 0 && e.powers.is_empty(), "first enemy values")?;
        let first = first_move(e.enemy_id);
        require(e.intent_id == first && e.move_history == [first], "first selected move/history")?;
    }
    if !full {
        let owned = OwnedPiles::from_legacy(&scenario.piles);
        validate_cards(&owned, None,std::iter::empty(),LEGACY_CARD_LIMIT)?;
    }
    validate_rng(&scenario.rng, &scenario.enemies[0].instance_id, full)
}

impl Combat {
    #[cfg(feature = "fuzz-diagnostics")]
    pub(crate) fn fuzz_validate_runtime(&self) -> Result<(), InputError> { validate_runtime(&self.state) }
    #[cfg(test)] pub(crate) fn mark_watcher_act3_for_test(&mut self){if let Some(context)=self.state.item_context.as_mut(){context.mark_watcher_act3_for_test();}}
    pub(crate) fn validate_permanent_mutations_for_run(&self)->Result<(),InputError>{super::cards::defect::validate_mutations(&self.state)}
    pub fn permanent_card_mutations(&self)->&[super::PermanentCardMutation]{&self.state.defect.permanent_mutations}
    pub(crate) fn permanent_gains(&self)->&[super::model::PermanentCardGain]{&self.state.permanent_gains}
    pub fn permanent_card_upgrades(&self)->&[super::PermanentCardUpgrade]{&self.state.watcher.permanent_upgrades}
    /// Whether a pending ordinary player end-turn is owned by Vault and should
    /// resume directly at the next player start, skipping MonsterStart/EndRound.
    pub fn extra_turn_pending(&self)->bool{self.state.extra_turn_pending}
    /// The amount Deva Form grants at the next player recharge, or zero when absent.
    pub fn deva_form_energy_gain(&self)->i32{self.state.watcher.deva_energy_gain}
    /// The most recently completed play type, which is the previous type seen by the next card.
    pub fn previous_card_type(&self)->Option<crate::content::CardType>{self.state.played_card_types.last().copied()}
    pub(crate) fn validate_permanent_upgrades_for_run(&self)->Result<(),InputError>{super::cards::watcher::validate_permanent_upgrades(&self.state)}
    /// Enqueue a typed full-runtime lifecycle event through the authoritative
    /// resolver. Producers supply owned source/target identities; hook handlers
    /// and resulting effects remain combat-owned.
    pub fn enqueue_hook(&mut self, event: super::HookEvent) -> Result<(), crate::run::RunError> {
        if !self.state.full_runtime { return Err(crate::run::RunError::InvalidAction); }
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if self.state.phase != Phase::Decision || super::view::ready(&self.state).is_err() {
            return Err(crate::run::RunError::InvalidAction);
        }
        if event.hook == Hook::CombatStarted
            && self.state.hook_events.iter().any(|record| record.hook == Hook::CombatStarted) {
            return Err(crate::run::RunError::InvalidAction);
        }
        let effect = Effect { source: event.source.clone(), target: event.target.clone(), kind: EffectKind::Hook(event.hook) };
        validate_effect(&effect, &self.state).map_err(|_| crate::run::RunError::InvalidAction)?;
        self.state.resolved_effects = 0;
        self.state.pending.push_back(effect);
        let transition = resolve(&mut self.state);
        self.refresh_legacy_cache();
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        match transition.status {
            TransitionStatus::Decision | TransitionStatus::Terminal => Ok(()),
            TransitionStatus::Selection => self.accept_opened_choice(),
            TransitionStatus::Fault => Err(crate::run::RunError::InvalidAction),
        }
    }

    /// An accepted action whose resolution suspended on a newly opened player
    /// choice has changed state, so it is accepted when that choice owns a valid
    /// suspended continuation, and is otherwise a retained fault (never a
    /// rejection after mutation).
    fn accept_opened_choice(&mut self)->Result<(),crate::run::RunError>{
        if let Err(error)=validate_open_selection(&self.state){
            super::model::mark_fault(&mut self.state,FaultKind::Invariant,format!("accepted action opened an unowned selection: {error:?}"));
            return Err(retained_fault(&self.state))
        }
        Ok(())
    }

    pub(crate) fn install_item_context(&mut self, context: crate::items::CombatItemContext)
        -> Result<(), crate::run::RunError> {
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if !self.state.full_runtime || self.state.item_context.is_some()
            || self.state.phase != Phase::Decision || super::view::ready(&self.state).is_err() {
            return Err(crate::run::RunError::InvalidAction);
        }
        self.state.item_context = Some(context);
        Ok(())
    }

    pub(crate) fn native_generation_character(&self)->Option<crate::content::Character>{self.state.silent.source_character}

    pub(crate) fn item_context(&self) -> Option<&crate::items::CombatItemContext> {
        self.state.item_context.as_ref()
    }

    /// Actual combat-owned values needed to prepare a manual potion use. This
    /// narrow crate-private projection is not part of the public observation.
    pub(crate) fn native_potion_use_state(&self)
        -> Result<(Phase, i32, i32, Vec<EnemyHandle>), crate::run::RunError>
    {
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if !self.state.full_runtime || super::view::ready(&self.state).is_err() {
            return Err(crate::run::RunError::InvalidAction);
        }
        let live_targets = self.state.enemies.iter()
            .filter(|enemy| enemy.targetable())
            .map(|enemy| enemy.instance_id.clone()).collect();
        Ok((self.state.phase, self.state.player.hp, self.state.player.max_hp, live_targets))
    }

    pub(crate) fn normal_potion_damage_to(&self,target:&EnemyHandle,base:i32)->Result<i32,crate::run::RunError>{
        if self.state.phase!=Phase::Decision{return Err(crate::run::RunError::InvalidAction)}
        let enemy=self.state.enemies.iter().find(|enemy|&enemy.instance_id==target
            &&enemy.life==super::ActorLife::Active&&enemy.hp>0).ok_or(crate::run::RunError::InvalidAction)?;
        super::cards::normal_potion_damage(&self.state,base,enemy)
    }

    pub(crate) fn preflight_native_effects(&self, effects: &[Effect]) -> Result<(), crate::run::RunError> {
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if !self.state.full_runtime || self.state.phase != Phase::Decision
            || super::view::ready(&self.state).is_err()
            {
            return Err(crate::run::RunError::InvalidAction);
        }
        for effect in effects {
            validate_effect(effect, &self.state).map_err(|_| crate::run::RunError::InvalidAction)?;
            if let (Some(Actor::Enemy(target)), EffectKind::Damage(_)) =
                (effect.target.as_ref(), &effect.kind) {
                if self.state.enemies.iter().find(|enemy| &enemy.instance_id == target)
                    .map_or(true, |enemy| enemy.hp <= 0) {
                    return Err(crate::run::RunError::InvalidAction);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn enqueue_native_effects(&mut self, effects: Vec<Effect>,
        next_items: Option<crate::items::CombatItemContext>) -> Result<(), crate::run::RunError> {
        self.enqueue_native_effects_with_relic_work(effects,next_items,crate::items::RelicHookWork::default())
    }

    pub(crate) fn enqueue_native_effects_with_relic_work(&mut self, mut effects: Vec<Effect>,
        next_items: Option<crate::items::CombatItemContext>,mut relic_work:crate::items::RelicHookWork)
        -> Result<(), crate::run::RunError> {
        let potion_sources=effects.iter().filter_map(|effect|match (&effect.source,&effect.kind) {
            (Source::Potion{slot,id},_) if super::cards::watcher::active(&self.state)=>Some((*slot,*id)),
            (Source::Potion{slot,id},EffectKind::SelectHandCardsAfterDraw{..})=>Some((*slot,*id)),
            (Source::Potion{slot,id:crate::content::PotionId::EnergyPotion},EffectKind::GainEnergy(_))=>Some((*slot,crate::content::PotionId::EnergyPotion)),_=>None,
        }).collect::<Vec<_>>();
        if !potion_sources.is_empty(){
            let complete_items=self.state.item_context.as_ref().is_some_and(|items|items.complete_items());
            if potion_sources.len()!=1&&!(complete_items&&potion_sources.iter().all(|source|*source==potion_sources[0])){
                return Err(crate::run::RunError::InvalidAction)
            }
            let (slot,id)=potion_sources[0];
            let Some(current)=self.state.item_context.as_ref() else{return Err(crate::run::RunError::InvalidAction)};
            let Some(next)=next_items.as_ref() else{return Err(crate::run::RunError::InvalidAction)};
            if current.potions().get(slot).copied().flatten()!=Some(id)
                ||next.potions().get(slot).copied().flatten().is_some()
                ||current.potions().len()!=next.potions().len()
                ||current.potions().iter().zip(next.potions()).enumerate()
                    .any(|(index,(before,after))|index!=slot&&before!=after)
                ||current.relics()!=next.relics()||current.counters()!=next.counters(){
                return Err(crate::run::RunError::InvalidAction)
            }
        }
        self.preflight_native_effects(&effects)?;
        for effect in relic_work.top.iter().chain(&relic_work.bottom){
            validate_effect(effect,&self.state).map_err(|_|crate::run::RunError::InvalidAction)?;
        }
        if next_items.is_some() && self.state.item_context.is_none() {
            return Err(crate::run::RunError::InvalidAction);
        }
        self.state.resolved_effects = 0;
        if let Some(items)=next_items {self.state.item_context=Some(items);}
        if let Err(error)=super::cards::watcher::capture(&mut self.state,&mut effects){
            self.state.current=effects.first().cloned();retain_error(&mut self.state,error);return Err(retained_fault(&self.state))
        }
        for effect in effects.into_iter().rev() { self.state.pending.push_front(effect); }
        if !relic_work.is_empty(){
            if let Err(error)=super::cards::watcher::capture(&mut self.state,&mut relic_work.top)
                .and_then(|_|super::cards::watcher::capture(&mut self.state,&mut relic_work.bottom)){
                self.state.current=relic_work.top.first().or_else(||relic_work.bottom.first()).cloned();
                retain_error(&mut self.state,error);return Err(retained_fault(&self.state))
            }
            if relic_work.direct_strength!=0 {
                super::powers::add_direct_strength(&mut self.state,relic_work.direct_strength)
                    .map_err(|_|crate::run::RunError::InvalidAction)?;
            }
            super::effects::queue_relic_work(&mut self.state,relic_work)
                .map_err(|_|crate::run::RunError::InvalidAction)?;
        }
        let transition = resolve(&mut self.state);
        self.refresh_legacy_cache();
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        match transition.status {
            TransitionStatus::Decision | TransitionStatus::Terminal => Ok(()),
            TransitionStatus::Selection => self.accept_opened_choice(),
            TransitionStatus::Fault => Err(crate::run::RunError::InvalidAction),
        }
    }

    pub fn legal_actions(&self) -> Result<Vec<Action>, AccessError> {
        if self.state.full_runtime { return Err(AccessError::NotReady); }
        super::view::legal_actions(&self.state)
    }

    pub fn public_view(&self) -> Result<PublicView, AccessError> {
        if self.state.full_runtime { return Err(AccessError::NotReady); }
        super::view::public_view(&self.state)
    }

    pub fn step(&mut self, action: &Action) -> Result<Transition, StepError> {
        if self.state.full_runtime { return Err(StepError::NotReady); }
        self.step_internal(action)
    }

    fn step_internal(&mut self, action: &Action) -> Result<Transition, StepError> {
        if self.state.fault.is_some() { return Err(StepError::Faulted); }
        if self.state.phase == Phase::Terminal { return Err(StepError::Terminal); }
        if self.state.phase != Phase::Decision || super::view::ready(&self.state).is_err() {
            return Err(StepError::NotReady);
        }
        // Preflight every caller-controlled condition and calculation before changing
        // ownership, energy, queues or the previous external step's dispatch budget.
        let prepared = match action {
            Action::EndTurn => None,
            Action::PlayCard { card_instance_id, target_id } => {
                let index = self.state.piles.hand.iter().position(|c| c.handle() == *card_instance_id)
                    .ok_or(StepError::InvalidAction)?;
                let card = &self.state.piles.hand[index];
                let (kind, upgraded, live) = if let Some(legacy) = card.legacy() {
                    (legacy.card_id, legacy.upgraded,
                        super::card_state::legacy_identity(legacy.card_id, 0, legacy.upgraded))
                } else if let Some(full) = card.full() {
                    (super::card_state::legacy_kind(full.id).ok_or(StepError::InvalidAction)?,
                        full.upgrades > 0, full.clone())
                } else { return Err(StepError::InvalidAction); };
                let stats = card_stats(kind, upgraded);
                let payment = super::card_state::payment(&live, self.state.player.energy, stats.cost)
                    .map_err(|_| StepError::InvalidAction)?;
                let target = match kind {
                    CardKind::Defend => {
                        if target_id.is_some() { return Err(StepError::InvalidAction); }
                        Actor::Player
                    }
                    CardKind::Strike | CardKind::Bash => {
                        let enemy = self.state.enemies.iter().find(|e| e.hp > 0
                            && target_id.as_ref() == Some(&e.instance_id)).ok_or(StepError::InvalidAction)?;
                        Actor::Enemy(enemy.instance_id.clone())
                    }
                };
                let strength = self.state.player.powers.iter().find(|p| p.id == PowerId::Strength)
                    .map_or(0, |p| p.state.amount);
                let vulnerable = match &target {
                    Actor::Enemy(id) => self.state.enemies.iter().find(|e| &e.instance_id == id)
                        .map_or(false, |e| e.powers.iter().any(|p| p.id == PowerId::Vulnerable && p.state.amount > 0)),
                    Actor::Player => false,
                };
                let damage = if kind == CardKind::Defend { 0 } else {
                    rules::normal_damage(stats.damage, strength, vulnerable).map_err(|_| StepError::InvalidAction)?
                };
                Some((index, stats, target, damage, payment.remaining_energy, kind == CardKind::Defend))
            }
        };
        self.state.resolved_effects = 0;
        self.state.phase = Phase::PlayerAction;
        if let Some((index, stats, target, damage, remaining_energy, defend)) = prepared {
            let observed_before=super::observe::mark(&self.state);
            let mut card = self.state.piles.hand.remove(index);
            let card_id = card.handle();
            let source = Source::Card(card_id.clone());
            if let Some(full) = card.full_mut() { full.local.free_play = false; }
            self.state.in_play = Some(card);
            self.state.player.energy = remaining_energy;
            super::observe::changes(&self.state,observed_before,&source);
            if self.state.full_runtime {
                self.state.pending.push_back(Effect { source: source.clone(), target: Some(target.clone()),
                    kind: EffectKind::Hook(Hook::CardPlayed) });
            }
            self.state.pending.push_back(Effect { source: source.clone(), target: Some(target.clone()),
                kind: if defend { EffectKind::GainBlock(stats.block) }
                    else { EffectKind::Damage(DamagePayload::Fixed(damage)) } });
            if stats.vulnerable > 0 {
                self.state.pending.push_back(Effect { source: source.clone(), target: Some(target),
                    kind: EffectKind::ApplyPower { id: PowerId::Vulnerable, amount: stats.vulnerable } });
            }
            self.state.pending.push_back(Effect { source, target: None, kind: EffectKind::FinishCard });
            self.state.pending.push_back(Effect { source: Source::None, target: None, kind: EffectKind::Decision });
        } else {
            self.state.pending.push_back(Effect { source: Source::None, target: None, kind: EffectKind::EndPlayerTurn });
        }
        let transition = resolve(&mut self.state);
        self.refresh_legacy_cache();
        Ok(transition)
    }

    /// Enter combat from a run-owned deck. The single combat state and resolver
    /// are reused; this entry shuffles and draws before publishing the decision.
    pub fn enter(entry: CombatEntry) -> Result<Self, crate::run::RunError> {
        match Self::enter_with_item_context(entry, &mut None) {
            Ok(combat) => Ok(combat),
            Err(CombatEntryFailure::Rejected(error)) => Err(error),
            Err(CombatEntryFailure::Faulted { fault, .. }) => Err(crate::run::RunError::Faulted(fault)),
        }
    }

    /// Lossless run bridge entry. Rejection before inventory transfer leaves
    /// `item_context` untouched; a post-transfer fault owns the mutated combat.
    pub fn enter_with_item_context(entry: CombatEntry,
        item_context: &mut Option<crate::items::CombatItemContext>)
        -> Result<Self, CombatEntryFailure> {
        Self::enter_with_public_knowledge(entry, item_context, false)
    }

    /// `enter_with_item_context`, maintaining public knowledge (`combat::knowledge`) when `public_knowledge` is set: the
    /// Run sets it for the profiles that publish it (Standard, `standard-combat-v1`); every other entry leaves it off.
    pub fn enter_with_public_knowledge(entry: CombatEntry,
        item_context: &mut Option<crate::items::CombatItemContext>, public_knowledge: bool)
        -> Result<Self, CombatEntryFailure> {
        Self::enter_with_opening_limit(entry, item_context, public_knowledge, super::model::ISSUED_COMBAT_CARDS_LIMIT)
    }

    /// `enter_with_public_knowledge` whose native opening (through the first published decision) issues at most
    /// `opening_issue_limit` identities (spire-k79: 999 for a standalone Standard entry, preserving its supplied-entry
    /// bound and its typed retained opening fault). The runtime limit applies from the opening boundary on.
    pub(crate) fn enter_with_opening_limit(entry: CombatEntry,
        item_context: &mut Option<crate::items::CombatItemContext>, public_knowledge: bool, opening_issue_limit: u32)
        -> Result<Self, CombatEntryFailure> {
        if let Some(items) = item_context.as_ref() {
            crate::items::validate_combat_inventory(items,entry.setup.character).map_err(CombatEntryFailure::Rejected)?;
        }
        let setup = entry.setup;
        if entry.cards.is_empty() || setup.enemies.is_empty() || setup.enemies.len() > 9 {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        if entry.opening_draw > 10 {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("opening draw exceeds hand cap")));
        }
        validate_player(&setup.player, false).map_err(|_| CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;
        if setup.player.hp == 0 || setup.player.block != 0 || !setup.player.powers.is_empty()
            || !valid_full_powers(&setup.player_powers)
            || setup.player_powers.iter().any(|power|power.id.0=="combust")
            || setup.shuffle_rng.id().domain() != Domain::RunCombatShuffle
            || setup.shuffle_rng.id().scope().len() != 1 {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        if setup.card_rng.id().domain() != Domain::RunCombatCardRandom
            || setup.card_rng.id().scope().len() != 1
            || setup.card_rng.id().scope()[0] != setup.shuffle_rng.id().scope()[0] {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        // One combat-level ascension (M29a2): every formation member's setup echo must agree,
        // and each species must be admitted there (typed interim / out-of-range rejection).
        let ascension=setup.enemies[0].ascension;
        if setup.enemies.iter().any(|enemy|enemy.ascension!=ascension) {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("combat enemies disagree on ascension")));
        }
        for enemy in &setup.enemies {
            super::enemies::ascension::species_admission(enemy.enemy_id,ascension)
                .map_err(|reason|CombatEntryFailure::Rejected(crate::run::RunError::Unsupported(reason)))?;
        }
        let expected_sampled_slots=setup.enemies.iter().enumerate().filter_map(|(slot,enemy)|match enemy.enemy_id{
            crate::content::EnemyId::LouseRed|crate::content::EnemyId::LouseGreen=>Some((slot as u32,super::FullIntentId::Bite)),
            crate::content::EnemyId::Darkling=>Some((slot as u32,super::FullIntentId::from_name("darkling_nip"))),_=>None,
        }).collect::<BTreeSet<_>>();
        if setup.enemy_damage_bases.keys().copied().collect::<BTreeSet<_>>() != expected_sampled_slots
            || setup.enemy_damage_bases.iter().any(|((slot,_),base)|match setup.enemies[*slot as usize].enemy_id{
                crate::content::EnemyId::Darkling=>!{let (lo,hi)=super::enemies::ascension::darkling_nip_range(ascension);(lo..=hi).contains(base)}||!matches!(setup.enemies[*slot as usize].initial_memory,Some(super::EnemyMemory::Darkling{nip,..}) if nip==*base),
                _=>{let (lo,hi)=super::enemies::ascension::louse_bite_range(ascension);!(lo..=hi).contains(base)},
            }) {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        let mut ids = BTreeSet::new();
        let mut ai_streams = Vec::new();
        for enemy in &setup.enemies {
            if !ids.insert(enemy.instance_id.clone()) || enemy.hp <= 0 || enemy.hp > enemy.max_hp
                || enemy.max_hp <= 0 || enemy.block != 0 || !valid_full_powers(&enemy.powers)
                || enemy.powers.iter().any(|power|power.id.0=="combust")
                || !enemy.profile.valid_for(enemy.enemy_id)
                || (matches!(enemy.enemy_id,crate::content::EnemyId::GiantHead|crate::content::EnemyId::Nemesis)
                    &&!super::enemies::act3::elites::valid_intent(enemy.enemy_id,enemy.intent.as_str()))
                || (matches!(enemy.enemy_id,crate::content::EnemyId::Deca|crate::content::EnemyId::Donu)
                    &&!super::enemies::act3::partners::valid_intent(enemy.enemy_id,enemy.intent.as_str()))
                || enemy.initial_memory.as_ref().is_some_and(|memory|!memory.valid_for(enemy.enemy_id))
                || matches!(enemy.initial_memory,Some(super::EnemyMemory::WrithingMass{parasite_pending:true,..}))
                || enemy.ai_rng.id().domain() != Domain::RunCombatEnemyAi
                || enemy.ai_rng.id().scope().len() != 2
                || enemy.ai_rng.id().scope()[0] != setup.shuffle_rng.id().scope()[0]
                || ai_streams.contains(enemy.ai_rng.id()) {
                return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
            }
            ai_streams.push(enemy.ai_rng.id().clone());
        }
        if setup.enemies.iter().any(|e|e.enemy_id==crate::content::EnemyId::GremlinLeader)
            && (setup.enemies.len()>4||setup.enemies.iter().filter(|e|e.enemy_id==crate::content::EnemyId::GremlinLeader).count()!=1
                ||setup.enemies.iter().any(|e|e.enemy_id!=crate::content::EnemyId::GremlinLeader&&!super::enemies::act2::gremlin_leader::is_small(e.enemy_id))){
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        let first = setup.enemies.first().unwrap();
        let rng = super::model::CombatRng { contract_id: RNG_CONTRACT_ID.into(),
            shuffle: setup.shuffle_rng.clone(), enemy_ai: first.ai_rng.clone(), enemy_instance_id: first.instance_id.clone() };
        let source_character=setup.character;
        // M40c: the opening rolls' public inputs, recorded once the item context (Runic Dome) is installed below.
        let openings=setup.enemies.iter().map(|e|(e.instance_id.clone(),e.enemy_id,e.opening.clone())).collect::<Vec<_>>();
        let mut combat = Self::build_full(setup, rng);
        combat.state.card_ids_issued.set_issue_limit(opening_issue_limit);
        combat.state.knowledge.maintained = public_knowledge;
        if source_character!=crate::content::Character::Defect&&combat.state.character.orb_slots.is_empty()&&item_context.as_ref().is_some_and(|items|items.complete_items()&&items.owns_relic(crate::content::RelicId::PrismaticShard)){combat.state.character.orb_slots.resize(1,None);}
        if source_character==crate::content::Character::Defect||entry.cards.iter().any(|card|super::generation::needs_character(card.id))||item_context.as_ref().is_some_and(|items|items.shared_generated_profile()||items.m21_profile()||items.complete_cards()){combat.state.silent.source_character=Some(source_character);}
        // M26 overlay trackers (design §5.2): the union of the Heart contexts' history trackers.
        combat.state.silent.history_enabled=entry.cards.iter().any(|card|super::cards::requires_draw_history(card.id))||item_context.as_ref().is_some_and(|items|items.shared_generated_profile()||items.m21_profile()||items.complete_cards());
        if combat.state.enemies.iter().any(|enemy|matches!(enemy.enemy_id,ActorEnemyId::Full(crate::content::EnemyId::Looter|crate::content::EnemyId::Mugger)))
            ||entry.cards.iter().any(|card|card.id==crate::content::CardId::HandOfGreed)
            // M25 gold producers: Wish (FameAndFortune) and a Foreign Influence Hand of Greed.
            ||item_context.as_ref().is_some_and(|items|items.m25_profile())
                &&entry.cards.iter().any(|card|matches!(card.id,crate::content::CardId::Wish|crate::content::CardId::ForeignInfluence))
            ||item_context.as_ref().is_some_and(|items|items.shared_generated_profile()||items.complete_cards()){
            combat.state.thief_gold=Some(Default::default());
        }
        super::enemies::act2::collector::validate_slots(&combat.state)
            .map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;
        super::enemies::act3::reptomancer::validate_slots(&combat.state)
            .map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;
        super::enemies::act2::stasis::validate_custody(&combat.state)
            .map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;
        let prebattle = combat.state.enemies.iter().try_fold(Vec::new(), |mut work, actor| {
            work.extend(super::enemies::prebattle_work(actor, combat.state.ascension).map_err(|_|
                CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("invalid enemy prebattle setup")))?);
            Ok::<_, CombatEntryFailure>(work)
        })?;
        super::effects::refresh_enemy_values(&mut combat.state)
            .map_err(|_| CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("invalid full combat damage setup")))?;
        let mut issued = BTreeSet::new();
        for mut live in entry.cards {
            if item_context.as_ref().is_some_and(|items|items.complete_cards()){super::cards::initialize_complete(&mut live).map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;}
            else if item_context.as_ref().is_some_and(|items|items.m25_profile()){super::cards::watcher::initialize_m25_profile(&mut live).map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;}
            else if item_context.as_ref().is_some_and(|items|items.m21_profile()){super::cards::watcher::initialize_profile(&mut live).map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?;}
            if live.instance.0 == 0 || !issued.insert(live.instance) {
                return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
            }
            if let CombatCardRef::Permanent(instance) = &live.origin {
                if *instance != live.instance { return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction)); }
            }
            combat.state.card_ids_issued.insert(super::card_state::handle(live.instance));
            combat.state.piles.draw.push(OwnedCard::Full(live));
        }
        if !(1..=999).contains(&issued.len()) {
            return Err(CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction));
        }
        // The finite M21–M25 Watcher profiles define their canonical master order by this sort (their
        // decks are authored lists). Every Complete-admission Run (the Standard Run; the M26/M27 supplied
        // diagnostics, whose decks are pre-sorted by this key) shuffles its master deck as is, as the
        // source does (M30 G4, PM ruling W1).
        if item_context.as_ref().is_some_and(|items|items.m21_profile()&&!items.master_order()){combat.state.piles.draw.sort_by_key(|c|{let c=c.full().unwrap();(c.id.as_str(),c.upgrades,c.instance.0)});}
        let (shuffled, next) = super::rng::shuffle(&combat.state.rng.shuffle, &combat.state.piles.draw)
            .map_err(|_| CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("full combat shuffle failed")))?;
        combat.state.rng.shuffle = next;
        combat.state.piles.draw = shuffled;
        super::knowledge::note(&mut combat.state,super::knowledge::PileOp::Shuffled);
        // Master energy is prepared once before transfer. Slaver's Collar keeps its
        // accepted temporary/cleanup lifecycle; every relic bonus comes from the shared G1 law.
        let serpent=item_context.as_ref().is_some_and(|items|
            items.m15_profile()&&items.owns_relic(crate::content::RelicId::RingOfTheSerpent));
        // M27 seam: Snecko Eye grants two complete-item hand slots for opening and recurring draws.
        let snecko=item_context.as_ref().is_some_and(|items|
            items.complete_items()&&items.owns_relic(crate::content::RelicId::SneckoEye));
        let elite_or_boss=item_context.as_ref().is_some_and(|items|items.battle.elite_trigger||items.battle.boss);
        let collar=item_context.as_ref().is_some_and(|items|items.owns_relic(crate::content::RelicId::SlaversCollar)&&elite_or_boss);
        let energy_bonus=item_context.as_ref().map_or(0,|items|crate::items::laws::master_energy(items,elite_or_boss));
        let master=combat.state.player.max_energy.checked_add(energy_bonus).filter(|n|*n<=999)
            .ok_or(CombatEntryFailure::Rejected(crate::run::RunError::Unsupported("combat relic master energy overflow")))?;
        combat.state.item_context=item_context.take();
        super::hidden_moves::record_openings(&mut combat.state,openings);
        // The entry-only G4 flag never survives into combat state.
        if let Some(items)=combat.state.item_context.as_mut(){items.clear_master_order();}
        let _observation=super::observe::bind_entry(&combat);
        if let Some(items)=combat.state.item_context.as_mut(){items.collar_activated=collar;}
        combat.state.player.max_energy=master;
        if serpent {
            combat.state.player.draw_per_turn=(combat.state.player.draw_per_turn+1).min(10);
        }
        if snecko {
            combat.state.player.draw_per_turn=combat.state.player.draw_per_turn.saturating_add(2).min(10);
        }
        if let Err(error)=super::effects::refresh_enemy_values(&mut combat.state){
            super::model::mark_fault(&mut combat.state,FaultKind::Invariant,format!("item damage modifier refresh failed: {error:?}"));
            let crate::run::RunError::Faulted(fault)=retained_fault(&combat.state) else {
                unreachable!("retained item modifier fault has typed RunFault")
            };
            combat.refresh_legacy_cache();
            return Err(CombatEntryFailure::Faulted{combat:Box::new(combat),fault});
        }
        // Ninja Scroll's ordinary generated Shivs are created at its owned
        // pre-draw checkpoint, before the standard opening hand is dealt.
        let mut startup_facts=crate::items::dispatch::PhaseFacts::new(None,combat.state.player.hp,combat.state.player.max_hp,combat.state.player.block);
        super::effects::fill_combat_entry_facts(&mut startup_facts,&combat.state);
        let startup_work=if let Some(items)=combat.state.item_context.as_mut(){
            crate::items::startup_work_with_facts(items,&startup_facts).map_err(|_|CombatEntryFailure::Rejected(crate::run::RunError::InvalidAction))?
        }else{vec![]};
        let deferred_startup_offer=combat.state.item_context.as_ref().is_some_and(|items|items.complete_items())
            &&startup_work.iter().any(|effect|matches!(&effect.kind,EffectKind::Generate(work) if work.offer.is_some()));
        if deferred_startup_offer{
            // M27 seam: keep an offer-producing startup relic ahead of its opening-draw continuation.
            combat.state.pending.extend(startup_work);
        }else if !startup_work.is_empty(){
            combat.state.pending.extend(startup_work);
            let startup=settle(&mut combat.state,super::model::ResolveMarks::default());
            if startup.status==TransitionStatus::Fault{
                let crate::run::RunError::Faulted(fault)=retained_fault(&combat.state) else {
                    unreachable!("retained pre-draw item fault has typed RunFault")
                };
                combat.refresh_legacy_cache();
                return Err(CombatEntryFailure::Faulted{combat:Box::new(combat),fault});
            }
            combat.state.resolved_effects=0;
        }
        // Intrinsic Innate cards join the ordinary opening draw rather than
        // competing for one of its slots. Keep the existing ten-card cap; any
        // additional Innate descriptors remain owned in the draw pile.
        let opening_draw=entry.opening_draw.saturating_add(usize::from(serpent))
            .saturating_add(2*usize::from(snecko)).min(10);
        if combat.state.item_context.as_ref().is_some_and(|items|items.m21_profile()){
            combat.state.phase=Phase::PlayerStart;
            combat.state.pending.push_back(Effect{source:Source::None,target:Some(Actor::Player),kind:EffectKind::Hook(Hook::CombatStartedPreDraw)});
            combat.state.pending.push_back(Effect{source:Source::None,target:Some(Actor::Player),kind:EffectKind::OpeningHand{count:opening_draw}});
        }else if deferred_startup_offer{
            // M27 seam: the opening draw remains queued behind a pre-draw relic offer.
            combat.state.pending.push_back(Effect{source:Source::None,target:Some(Actor::Player),kind:EffectKind::OpeningHand{count:opening_draw}});
        }else{
            let count=super::piles::opening_hand_count(&combat.state,opening_draw);
            for _ in 0..count{if let Some(callback)=super::piles::deal_opening_one(&mut combat.state){combat.state.pending.push_back(callback);}}
        }
        if combat.state.item_context.as_ref().is_some_and(|items|items.m20_profile()||items.complete_cards()||deferred_startup_offer)
            &&combat.state.pending_selection.is_none()&&combat.state.silent.card_offer.is_none(){
            combat.state.phase=Phase::PlayerStart;
        }
        combat.state.player.energy = combat.state.player.max_energy;
        combat.state.pending.extend(prebattle);
        combat.state.pending.push_back(Effect { source: Source::None, target: None,
            kind: EffectKind::Hook(Hook::CombatStarted) });
        combat.state.pending.push_back(Effect { source:Source::Actor(Actor::Player),
            target:Some(Actor::Player),kind:EffectKind::Hook(Hook::TurnStartedPreDraw) });
        // The opening decision follows the first turn-start checkpoint. This
        // keeps prebattle arming and first-turn relic work on the same resolver.
        combat.state.pending.push_back(Effect { source: Source::Actor(Actor::Player),
            target: Some(Actor::Player), kind: EffectKind::Hook(Hook::TurnStarted) });
        if combat.state.item_context.as_ref().is_some_and(|items|items.m20_profile()||items.m21_profile()||items.complete_cards()){
            combat.state.pending.push_back(Effect{source:Source::None,target:None,kind:EffectKind::Decision});
        }
        let entry_transition = resolve(&mut combat.state);
        if entry_transition.status == TransitionStatus::Fault {
            let crate::run::RunError::Faulted(fault) = retained_fault(&combat.state) else {
                unreachable!("retained combat fault has typed RunFault")
            };
            combat.refresh_legacy_cache();
            return Err(CombatEntryFailure::Faulted { combat: Box::new(combat), fault });
        }
        if let Err(error) = validate_runtime(&combat.state) {
            super::model::mark_fault(&mut combat.state, super::FaultKind::Invariant, format!("{error:?}"));
            let crate::run::RunError::Faulted(fault) = retained_fault(&combat.state) else {
                unreachable!("post-mutation validation fault has typed RunFault")
            };
            combat.refresh_legacy_cache();
            return Err(CombatEntryFailure::Faulted { combat: Box::new(combat), fault });
        }
        // spire-k79: the opening ends at its first published decision; later work issues up to the runtime limit. A
        // faulted opening keeps its limit: that combat is frozen and never allocates again.
        combat.state.card_ids_issued.set_issue_limit(super::model::ISSUED_COMBAT_CARDS_LIMIT);
        combat.refresh_legacy_cache();
        super::observe::capture_boundary(&combat,CombatBoundaryKind::Entry);
        Ok(combat)
    }

    /// Read a full-mode card/EndTurn menu at a ready decision without advancing
    /// state or RNG. Unsupported handlers are errors, not a silently reduced
    /// profile. Selection screens expose only the captured eligible picks.
    pub fn legal_actions_full(&self) -> Result<Vec<CombatAction>, crate::run::RunError> {
        if !self.state.full_runtime { return Err(crate::run::RunError::InvalidAction); }
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if self.state.phase == Phase::Selection {
            if let Some(choice)=&self.state.watcher.stance_choice{
                super::cards::watcher::validate_choice(&self.state).map_err(|_|crate::run::RunError::InvalidAction)?;
                return Ok(choice.options.iter().map(|stance|CombatAction::ChooseStance{stance:*stance}).collect())
            }
            if let Some(offer)=&self.state.silent.card_offer {
                validate_runtime(&self.state).map_err(|_|crate::run::RunError::InvalidAction)?;
                let mut actions=(0..offer.cards.len()).map(|index|CombatAction::ChooseCardOffer{index:index as u32}).collect::<Vec<_>>();
                if offer.optional{actions.push(CombatAction::SkipCardOffer);}
                return Ok(actions);
            }
            let selection = self.state.pending_selection.as_ref().ok_or(crate::run::RunError::InvalidAction)?;
            let mut actions = Vec::new();
            for candidate in &selection.candidates {
                let instance = candidate.as_str().parse().map_err(|_| crate::run::RunError::InvalidAction)?;
                if self.preflight_full_selection(instance).is_ok() { actions.push(CombatAction::SelectCard { instance }); }
            }
            if super::cards::watcher::modal(selection.operation){for selected in &selection.selected{
                actions.push(CombatAction::DeselectCard{instance:selected.as_str().parse().map_err(|_|crate::run::RunError::InvalidAction)?});
            }}
            // Confirm is published whenever the selected count allows it, so a selection always has
            // a completing action. A commit the preflight rejects fails with no state change, so a
            // preflight defect stays visible as a rejected published action, not a dead-end menu.
            if (selection.minimum < selection.maximum||super::cards::watcher::modal(selection.operation)) && selection.selected.len() >= selection.minimum {
                actions.push(CombatAction::ConfirmSelection);
            }
            return Ok(actions);
        }
        super::view::ready(&self.state).map_err(|_| crate::run::RunError::InvalidAction)?;
        if self.state.phase == Phase::Terminal { return Ok(vec![]); }
        let targets = std::iter::once(None).chain(self.state.enemies.iter().enumerate()
            .filter(|(_, enemy)| enemy.life == super::ActorLife::Active && enemy.hp > 0)
            .map(|(slot, _)| Some(TargetId(slot as u64 + 1)))).collect::<Vec<_>>();
        let mut actions = Vec::new();
        let mut projection = super::cards::Projection::new(&self.state);
        for owned in &self.state.piles.hand {
            let card = owned.full().ok_or(crate::run::RunError::Unsupported("legacy card in full combat menu"))?;
            for target in &targets {
                let action = CombatAction::PlayCard { instance: card.instance.0, target: *target };
                match super::cards::prepare_projected(self, &action, &mut projection) {
                    Ok(_) => actions.push(action),
                    Err(crate::run::RunError::InvalidAction) => (),
                    Err(error) => return Err(error),
                }
            }
        }
        if let Some(items) = &self.state.item_context {
            if items.complete_items(){
                actions.extend(items.potions().iter().enumerate().filter_map(|(slot,potion)|
                    potion.is_some().then_some(CombatAction::DiscardPotion{slot})));
            }
            for slot in 0..items.potions().len() {
                for target in &targets {
                    let owner = self.full_target(*target)?;
                    match crate::items::prepare_combat_potion(self, slot, owner, false) {
                        Ok(_) => actions.push(CombatAction::UsePotion { slot, target: *target }),
                        Err(crate::run::RunError::InvalidAction) => (),
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        actions.push(CombatAction::EndTurn);
        Ok(actions)
    }

    /// Full-run action adapter. Target ids are stable 1-based actor slots for
    /// this encounter; dead actors retain their slot and cannot be selected.
    pub fn step_full(&mut self, action: &CombatAction) -> Result<(), crate::run::RunError> {
        self.step_full_unchecked(action)?;
        // An accepted step that stops at a selection has mutated the combat, so the boundary must be the consistent state
        // `public_full` publishes; otherwise it is a retained Invariant fault, never a later `InvalidAction` for an
        // action the mask offered (spire-3xq).
        if self.state.phase==Phase::Selection{
            if let Err(error)=validate_runtime(&self.state){
                self.state.attempted_action=Some(action.clone());
                super::model::mark_fault(&mut self.state,FaultKind::Invariant,format!("accepted action reached an inconsistent selection: {error:?}"));
                return Err(retained_fault(&self.state))
            }
        }
        Ok(())
    }

    fn step_full_unchecked(&mut self, action: &CombatAction) -> Result<(), crate::run::RunError> {
        if !self.state.full_runtime { return Err(crate::run::RunError::InvalidAction); }
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if let CombatAction::ChooseStance{stance}=action{
            super::cards::watcher::validate_choice(&self.state).map_err(|_|crate::run::RunError::InvalidAction)?;
            let choice=self.state.watcher.stance_choice.as_ref().unwrap();
            if !choice.options.contains(stance){return Err(crate::run::RunError::InvalidAction)}
            let choice=self.state.watcher.stance_choice.take().unwrap();
            self.state.watcher.resolving_stance_choice=Some(choice.clone());self.state.phase=choice.resume_phase;self.state.attempted_action=Some(action.clone());self.state.resolved_effects=0;
            let SelectionParent::Potion{slot,id}=choice.parent else{unreachable!()};
            self.state.pending.push_front(Effect{source:Source::Potion{slot,id},target:Some(Actor::Player),kind:EffectKind::Character(CharacterEffect::Stance(*stance))});
            let transition=resolve(&mut self.state);self.refresh_legacy_cache();
            if transition.status==TransitionStatus::Fault{return Err(retained_fault(&self.state))}
            self.state.watcher.resolving_stance_choice=None;self.state.attempted_action=None;return Ok(())
        }
        if matches!(action,CombatAction::ChooseCardOffer{..}|CombatAction::SkipCardOffer){return self.choose_card_offer(action)}
        if let CombatAction::DeselectCard{instance}=action {
            let selection=self.state.pending_selection.as_ref().ok_or(crate::run::RunError::InvalidAction)?;
            if self.state.phase!=Phase::Selection||!super::cards::watcher::modal(selection.operation){return Err(crate::run::RunError::InvalidAction)}
            super::cards::watcher::validate_selection(&self.state,selection).map_err(|_|crate::run::RunError::InvalidAction)?;
            let handle=CardHandle::parse(&instance.to_string()).map_err(|_|crate::run::RunError::InvalidAction)?;
            let at=selection.selected.iter().position(|id|id==&handle).ok_or(crate::run::RunError::InvalidAction)?;
            self.state.pending_selection.as_mut().unwrap().selected.remove(at);return Ok(())
        }
        if let CombatAction::SelectCard { instance } = action {
            return self.select_full_card(*instance);
        }
        if matches!(action,CombatAction::ConfirmSelection){return self.confirm_full_selection()}
        // Reject non-decision and terminal actions before an unsupported handler
        // can accept/fault them. This mirrors step_internal's phase boundary.
        if self.state.phase == Phase::Terminal || self.state.phase != Phase::Decision
            || super::view::ready(&self.state).is_err() {
            return Err(crate::run::RunError::InvalidAction);
        }
        if let CombatAction::DiscardPotion{slot}=action{
            let mut items=self.state.item_context.clone().ok_or(crate::run::RunError::InvalidAction)?;
            items.discard_potion(*slot)?;
            self.state.item_context=Some(items);
            self.refresh_legacy_cache();
            return Ok(())
        }
        if let CombatAction::UsePotion { slot, target } = action {
            let owner = self.full_target(*target)?;
            crate::items::prepare_combat_potion(self, *slot, owner.clone(), false)?;
            if let Some(target)=owner.as_ref(){self.face_toward_full_target(target)?;}
            self.state.attempted_action = Some(action.clone());
            let result = crate::items::use_combat_potion(self, *slot, owner, false);
            if self.state.fault.is_none() { self.state.attempted_action = None; }
            return result;
        }
        if matches!(action, CombatAction::PlayCard { .. }) {
            match super::cards::prepare(self, action) {
                Ok(prepared) => {
                    // M40c: the payload just prepared may have read the target's hidden intent (Fear No Evil).
                    let read=self.state.piles.hand.get(prepared.hand_index).and_then(super::model::OwnedCard::full).map(|card|card.id);
                    if let (Some(id),Some(Actor::Enemy(target)))=(read,prepared.target.clone()){super::hidden_moves::mark_card_read(&mut self.state,id,&target);}
                    if let Some(Actor::Enemy(target))=prepared.target.as_ref(){self.face_toward_full_target(target)?;}
                    let observed_before=super::observe::mark(&self.state);
                    let instance = prepared.instance;
                    let source = Source::Card(super::card_state::handle(instance));
                    let disposition=self.state.piles.hand.get(prepared.hand_index).and_then(super::model::OwnedCard::full)
                        .map_or(super::model::FinishDisposition::Natural,|card|
                            super::cards::ironclad::exhaust::per_use_disposition(&self.state,card));
                    let play_context=super::model::PlayContext{card:super::card_state::handle(instance),
                        target:prepared.target.clone(),energy_on_use:prepared.captured_energy,paid:prepared.paid,disposition};
                    self.state.resolved_effects = 0;
                    self.state.attempted_action = Some(action.clone());
                    self.state.phase = Phase::PlayerAction;
                    let mut card = self.state.piles.hand.remove(prepared.hand_index);
                    if let Some(full)=card.full_mut(){
                        full.local.free_play=false;
                        if prepared.exhaust_on_finish{full.local.exhaust_on_finish=true;}
                    }
                    self.state.in_play = Some(card);
                    self.state.play_context=Some(play_context);
                    self.state.player.energy = prepared.remaining_energy;
                    super::observe::changes(&self.state,observed_before,&source);
                    let mut prepared_effects=prepared.effects;
                    if let Err(error)=super::cards::capture_silent_targets(&mut self.state,&mut prepared_effects){
                        self.state.current=prepared_effects.iter().find(|effect|matches!(effect.kind,EffectKind::Silent(super::cards::SilentEffect::FlaskStart{..})|EffectKind::Generate(_)|EffectKind::Defect(_)|EffectKind::Alchemize{..})).cloned();
                        retain_error(&mut self.state,error);self.refresh_legacy_cache();return Err(retained_fault(&self.state));
                    }
                    if let Err(error)=super::cards::ironclad::autoplay::capture_havoc_targets(&mut self.state,&mut prepared_effects){
                        self.state.pending.push_back(Effect{source:source.clone(),target:None,kind:EffectKind::Hook(Hook::CardPlayed)});
                        let current=prepared_effects.iter().find(|effect|matches!(effect.kind,EffectKind::Ironclad(super::cards::IroncladEffect::HavocTop{..}))).cloned();
                        self.state.current=current;
                        super::model::mark_fault(&mut self.state,FaultKind::RngExhausted,format!("accepted Havoc target selection failed: {error:?}"));
                        self.refresh_legacy_cache();
                        return Err(retained_fault(&self.state));
                    }
                    self.state.pending.push_back(Effect { source: source.clone(),
                        target: prepared.target, kind: EffectKind::Hook(Hook::CardPlayed) });
                    self.state.pending.extend(prepared_effects);
                    self.state.pending.push_back(Effect { source: source.clone(), target: None, kind: EffectKind::Hook(Hook::CardAfterUse) });
                    self.state.pending.push_back(Effect { source, target: None, kind: EffectKind::FinishCard });
                    self.state.pending.push_back(Effect { source: Source::None,
                        target: None, kind: EffectKind::Decision });
                    let transition = resolve(&mut self.state);
                    self.refresh_legacy_cache();
                    if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
                    self.state.attempted_action = None;
                    return match transition.status {
                        TransitionStatus::Decision | TransitionStatus::Terminal
                        | TransitionStatus::Selection => Ok(()),
                        TransitionStatus::Fault => Err(crate::run::RunError::InvalidAction),
                    };
                }
                Err(crate::run::RunError::Unsupported(_)) => (),
                Err(error) => return Err(error),
            }
        }
        let old = match action {
            CombatAction::ChooseStance{..}|CombatAction::DeselectCard{..}|CombatAction::ChooseCardOffer{..}|CombatAction::SkipCardOffer=>return Err(crate::run::RunError::InvalidAction),
            CombatAction::EndTurn => Action::EndTurn,
            CombatAction::SelectCard { .. } => unreachable!("selection is handled before combat-action translation"),
            CombatAction::ConfirmSelection => unreachable!("selection confirmation is handled before combat-action translation"),
            CombatAction::UsePotion { .. } => unreachable!("potions are handled before legacy translation"),
            CombatAction::DiscardPotion { .. } => unreachable!("discard is handled before legacy translation"),
            CombatAction::PlayCard { instance, target } => {
                let card = CardHandle::parse(&instance.to_string())
                    .map_err(|_| crate::run::RunError::InvalidAction)?;
                let owned = self.state.piles.hand.iter().find(|owned| owned.handle() == card)
                    .ok_or(crate::run::RunError::InvalidAction)?;
                let full = owned.full().ok_or(crate::run::RunError::InvalidAction)?;
                let target = match target {
                    None => None,
                    Some(TargetId(id)) if *id > 0 => self.state.enemies.get((*id - 1) as usize)
                        .filter(|e| e.life == super::ActorLife::Active && e.hp > 0)
                        .map(|e| e.instance_id.clone()),
                    Some(_) => None,
                };
                if matches!(action, CombatAction::PlayCard { target: Some(_), .. }) && target.is_none() {
                    return Err(crate::run::RunError::InvalidAction);
                }
                if super::card_state::legacy_kind(full.id).is_none() {
                    let card_name = full.id.as_str();
                    // This accepted action has its own dispatch budget, like the
                    // normal step_internal path, but only after every preflight.
                    self.state.resolved_effects = 0;
                    self.state.attempted_action = Some(action.clone());
                    super::model::mark_fault(&mut self.state, FaultKind::Unsupported,
                        format!("unhandled full-run card {card_name}"));
                    return Err(retained_fault(&self.state));
                }
                if target.is_none() && target_required(&self.state, &card) {
                    return Err(crate::run::RunError::InvalidAction);
                }
                Action::PlayCard { card_instance_id: card, target_id: target }
            }
        };
        self.state.attempted_action = Some(action.clone());
        let result = self.step_internal(&old);
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        self.state.attempted_action = None;
        result.map(|_| ()).map_err(|_| crate::run::RunError::InvalidAction)
    }

    fn full_target(&self, target: Option<TargetId>) -> Result<Option<EnemyHandle>, crate::run::RunError> {
        match target {
            None => Ok(None),
            Some(TargetId(id)) => id.checked_sub(1).and_then(|index| usize::try_from(index).ok())
                .and_then(|index| self.state.enemies.get(index))
                .filter(|enemy| enemy.life == ActorLife::Active && enemy.hp > 0)
                .map(|enemy| Some(enemy.instance_id.clone())).ok_or(crate::run::RunError::InvalidAction),
        }
    }

    fn face_toward_full_target(&mut self, target: &EnemyHandle) -> Result<(), crate::run::RunError> {
        let previous = self.state.facing;
        super::enemies::act4::shield_spear::face_toward(&mut self.state, target);
        if self.state.facing != previous {
            if let Err(error) = super::effects::refresh_enemy_values(&mut self.state) {
                retain_error(&mut self.state, EffectError::Invalid(error));
                return Err(retained_fault(&self.state));
            }
        }
        Ok(())
    }

    pub(crate) fn capture_distilled_chaos_targets(&mut self,effects:&mut [Effect])->Result<(),crate::run::RunError>{
        let mut living=self.state.enemies.iter().filter(|enemy|enemy.life==ActorLife::Active&&enemy.hp>0)
            .map(|enemy|enemy.instance_id.clone()).collect::<Vec<_>>();
        living.sort_by_key(|owner|self.state.actor_slots.get(owner).copied().unwrap_or(u8::MAX));
        let mut cursor=self.state.card_rng.clone().ok_or(crate::run::RunError::InvalidAction)?;
        for effect in effects {
            let EffectKind::Potion(super::PotionEffect::DistilledChaosTopCard{target,energy_on_use})=&mut effect.kind else{continue};
            if living.is_empty(){return Err(crate::run::RunError::InvalidAction)}
            let (index,next)=super::rng::uniform_below(&cursor,living.len() as u128)
                .map_err(|_|crate::run::RunError::InvalidAction)?;
            cursor=next;
            *target=Some(living[index as usize].clone());
            // Every top-card entry of the burst is created now, before any is used.
            *energy_on_use=self.state.player.energy;
        }
        self.state.card_rng=Some(cursor);
        Ok(())
    }

    fn preflight_full_selection(&self, instance: u64) -> Result<(), crate::run::RunError> {
        let Some(selection) = self.state.pending_selection.as_ref() else {
            return Err(crate::run::RunError::InvalidAction);
        };
        if self.state.phase != Phase::Selection { return Err(crate::run::RunError::InvalidAction); }
        let handle = CardHandle::parse(&instance.to_string()).map_err(|_| crate::run::RunError::InvalidAction)?;
        if !selection.candidates.contains(&handle) || selection.selected.contains(&handle)
            || selection.selected.len() >= selection.maximum { return Err(crate::run::RunError::InvalidAction); }
        let zone = if self.state.piles.hand.iter().any(|c| c.handle() == handle) { 0 }
            else if self.state.piles.draw.iter().any(|c| c.handle() == handle) { 1 }
            else if self.state.piles.discard.iter().any(|c| c.handle() == handle) { 2 }
            else if self.state.piles.exhaust.iter().any(|c| c.handle() == handle) { 3 }
            else { return Err(crate::run::RunError::InvalidAction); };
        let expected=match selection.source_zone {SelectionSourceZone::Hand=>0,SelectionSourceZone::Draw=>1,
            SelectionSourceZone::Discard=>2,SelectionSourceZone::Exhaust=>3};
        if zone!=expected{return Err(crate::run::RunError::InvalidAction)}
        if !matches!(selection.operation,SelectionOperation::RetrieveMemories|SelectionOperation::HologramRetrieve|SelectionOperation::SeekRetrieve|SelectionOperation::MeditateReturn)&&zone != 0 && selection.disposition == SelectionDisposition::Hand
            && self.state.piles.hand.len().saturating_add(selection.selected.len()).saturating_add(1) > 10 {
            return Err(crate::run::RunError::InvalidAction);
        }
        if selection.operation==SelectionOperation::Upgrade && (zone!=0 || !self.state.piles.hand.iter().filter_map(OwnedCard::full)
            .any(|card|super::card_state::handle(card.instance)==handle&&super::cards::ironclad::rules::can_upgrade(card.id,card.upgrades))){
            return Err(crate::run::RunError::InvalidAction)
        }
        Ok(())
    }

    fn select_full_card(&mut self, instance: u64) -> Result<(), crate::run::RunError> {
        self.preflight_full_selection(instance)?;
        let handle = CardHandle::parse(&instance.to_string()).map_err(|_| crate::run::RunError::InvalidAction)?;
        self.state.pending_selection.as_mut().unwrap().selected.push(handle.clone());
        if super::cards::watcher::modal(self.state.pending_selection.as_ref().unwrap().operation){return Ok(())}
        if self.state.pending_selection.as_ref().unwrap().selected.len()
            < self.state.pending_selection.as_ref().unwrap().maximum
            || self.state.pending_selection.as_ref().unwrap().minimum!=self.state.pending_selection.as_ref().unwrap().maximum { return Ok(()); }
        let result=self.commit_full_selection(CombatAction::SelectCard{instance});
        if result.is_err()&&self.state.fault.is_none(){
            if let Some(selection)=self.state.pending_selection.as_mut(){if selection.selected.last()==Some(&handle){selection.selected.pop();}}
        }
        result
    }

    fn confirm_full_selection(&mut self)->Result<(),crate::run::RunError>{
        let Some(selection)=self.state.pending_selection.as_ref() else{return Err(crate::run::RunError::InvalidAction)};
        if self.state.phase!=Phase::Selection||(selection.minimum==selection.maximum&&!super::cards::watcher::modal(selection.operation))
            ||selection.selected.len()<selection.minimum||selection.selected.len()>selection.maximum{
            return Err(crate::run::RunError::InvalidAction)
        }
        self.preflight_selection_commit(selection)?;
        self.commit_full_selection(CombatAction::ConfirmSelection)
    }

    fn preflight_selection_commit(&self,selection:&PendingSelection)->Result<(),crate::run::RunError>{
        use super::selection::{SelectionOperation,SelectionSourceZone};
        if selection.minimum>selection.maximum||selection.selected.len()<selection.minimum
            ||selection.selected.len()>selection.maximum{return Err(crate::run::RunError::InvalidAction)}
        match &selection.parent{
            SelectionParent::Card(parent) if self.state.in_play.as_ref().map(OwnedCard::handle).as_ref()==Some(parent)=>(),
            SelectionParent::Potion{slot,id} if self.state.in_play.is_none()&&valid_potion_slot(&self.state,*slot)
                &&(!matches!(id,crate::content::PotionId::Elixir|crate::content::PotionId::GamblersBrew|crate::content::PotionId::LiquidMemories)
                    ||self.state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(Option::is_none))=>(),
            SelectionParent::Relic(crate::content::RelicId::GamblingChip) if self.state.full_runtime
                &&self.state.in_play.is_none()&&self.state.phase==Phase::Selection
                &&selection.resume.phase==Phase::PlayerStart
                &&self.state.item_context.as_ref().is_some_and(|items|items.complete_items()
                    &&items.owns_relic(crate::content::RelicId::GamblingChip)
                    &&items.local(crate::content::RelicId::GamblingChip)==1)=>(),
            SelectionParent::Power{turn,id} if self.state.full_runtime&&*turn==self.state.turn&&power_selection_owner(&self.state,selection,id)=>(),
            SelectionParent::EndTurn{turn} if self.state.full_runtime&&self.state.in_play.is_none()
                &&self.state.phase==Phase::Selection&&*turn==self.state.turn
                &&self.state.temporary_retain.as_ref().is_none_or(|retain|retain.turn==*turn)
            &&self.state.pending.iter().filter(|effect|effect.kind==EffectKind::DiscardHand).count()==1=>(),
            _=>return Err(crate::run::RunError::InvalidAction),
        }
        if self.state.phase!=Phase::Selection||super::selection::validate_resume(&self.state,&selection.resume).is_err(){
            return Err(crate::run::RunError::InvalidAction)
        }
        if matches!(selection.operation,SelectionOperation::Retain)
            != matches!(selection.parent,SelectionParent::EndTurn{..})
            ||(selection.operation==SelectionOperation::Retain
                &&(selection.source_zone!=SelectionSourceZone::Hand
                    ||selection.disposition!=SelectionDisposition::Hand||selection.minimum!=0)){
            return Err(crate::run::RunError::InvalidAction)
        }
        if matches!(selection.parent,SelectionParent::Relic(crate::content::RelicId::GamblingChip))
            &&(selection.operation!=SelectionOperation::Move(SelectionDisposition::Discard)
                ||selection.source_zone!=SelectionSourceZone::Hand
                ||selection.disposition!=SelectionDisposition::Discard
                ||selection.minimum!=0||selection.maximum!=selection.candidates.len()
                ||selection.candidates!=self.state.piles.hand.iter().map(OwnedCard::handle).collect::<Vec<_>>()){
            return Err(crate::run::RunError::InvalidAction)
        }
        super::cards::watcher::validate_selection(&self.state,selection).map_err(|_|crate::run::RunError::InvalidAction)?;
        validate_blue_selection(&self.state,selection).map_err(|_|crate::run::RunError::InvalidAction)?;
        if selection.operation==SelectionOperation::RetrieveMemories {
            let valid=matches!(selection.parent,SelectionParent::Potion{ id:crate::content::PotionId::LiquidMemories,..})
                &&selection.source_zone==SelectionSourceZone::Discard&&selection.disposition==SelectionDisposition::Hand
                &&(1..=2).contains(&selection.minimum)&&selection.minimum==selection.maximum
                &&selection.candidates.len()>selection.maximum&&selection.selected.len()==selection.minimum;
            if !valid{return Err(crate::run::RunError::InvalidAction)}
        }
        let expected=match selection.source_zone{SelectionSourceZone::Hand=>0,SelectionSourceZone::Draw=>1,
            SelectionSourceZone::Discard=>2,SelectionSourceZone::Exhaust=>3};
        let mut unique=std::collections::BTreeSet::new();
        for id in &selection.selected{
            if !unique.insert(id)||!selection.candidates.contains(id){return Err(crate::run::RunError::InvalidAction)}
            let zone=if self.state.piles.hand.iter().any(|card|card.handle()==*id){0}
                else if self.state.piles.draw.iter().any(|card|card.handle()==*id){1}
                else if self.state.piles.discard.iter().any(|card|card.handle()==*id){2}
                else if self.state.piles.exhaust.iter().any(|card|card.handle()==*id){3}
                else{return Err(crate::run::RunError::InvalidAction)};
            if zone!=expected{return Err(crate::run::RunError::InvalidAction)}
            if selection.operation==SelectionOperation::Upgrade&&(zone!=0||!self.state.piles.hand.iter().filter_map(OwnedCard::full)
                .any(|card|super::card_state::handle(card.instance)==*id&&super::cards::ironclad::rules::can_upgrade(card.id,card.upgrades))){
                return Err(crate::run::RunError::InvalidAction)
            }
        }
        if matches!(selection.operation,SelectionOperation::CopyToHand{copies} if !self.state.full_runtime||selection.source_zone!=SelectionSourceZone::Hand||copies==0||copies>3){
            return Err(crate::run::RunError::InvalidAction)
        }
        if selection.operation==SelectionOperation::Setup {
            let owns_setup=matches!((&selection.parent,&self.state.in_play),
                (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                    &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Setup));
            if !self.state.full_runtime||!owns_setup||selection.source_zone!=SelectionSourceZone::Hand
                ||selection.disposition!=SelectionDisposition::DrawTop||selection.minimum!=1||selection.maximum!=1
                ||selection.selected.len()!=1 {
                return Err(crate::run::RunError::InvalidAction)
            }
        }
        if selection.operation==SelectionOperation::Bottomdeck {
            let valid_parent=matches!((&selection.parent,&self.state.in_play),
                (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                    &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Forethought));
            let upgraded=self.state.in_play.as_ref().and_then(OwnedCard::full).is_some_and(|card|card.upgrades>0);
            let expected_minimum=if upgraded{0}else{1};
            let expected_maximum=if upgraded{selection.candidates.len()}else{1};
            if !self.state.full_runtime||!valid_parent||selection.source_zone!=SelectionSourceZone::Hand
                ||selection.disposition!=SelectionDisposition::DrawTop
                ||selection.minimum!=expected_minimum||selection.maximum!=expected_maximum{
                return Err(crate::run::RunError::InvalidAction)
            }
        }
        if selection.operation==SelectionOperation::NightmareCapture {
            let owned_nightmare=matches!((&selection.parent,&self.state.in_play),
                (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                    &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Nightmare));
            if !owned_nightmare||self.state.next_nightmare_installation_id==0
                ||self.state.next_nightmare_installation_id.checked_add(1).is_none()
                ||selection.source_zone!=SelectionSourceZone::Hand
                ||selection.disposition!=SelectionDisposition::Hand||selection.minimum!=1||selection.maximum!=1
                ||selection.selected.len()!=1 {
                return Err(crate::run::RunError::InvalidAction)
            }
        }
        let destination_hand=selection.operation==SelectionOperation::ReturnFromExhaust
            ||selection.operation==SelectionOperation::NightmareCapture
            ||matches!(selection.operation,SelectionOperation::Move(SelectionDisposition::Hand));
        if !matches!(selection.operation,SelectionOperation::RetrieveMemories|SelectionOperation::HologramRetrieve|SelectionOperation::SeekRetrieve|SelectionOperation::MeditateReturn)&&destination_hand&&selection.source_zone!=SelectionSourceZone::Hand
            &&self.state.piles.hand.len().saturating_add(selection.selected.len())>10{
            return Err(crate::run::RunError::InvalidAction)
        }
        Ok(())
    }

    fn commit_full_selection(&mut self,action:CombatAction)->Result<(),crate::run::RunError>{
        let selection=self.state.pending_selection.as_ref().ok_or(crate::run::RunError::InvalidAction)?.clone();
        self.preflight_selection_commit(&selection)?;
        let parent_source=match &selection.parent{SelectionParent::Card(parent)=>Source::Card(parent.clone()),
            SelectionParent::Potion{slot,id}=>Source::Potion{slot:*slot,id:*id},
            SelectionParent::Relic(id)=>Source::Relic(*id),
            SelectionParent::EndTurn{..}|SelectionParent::Power{..}=>Source::Actor(Actor::Player)};
        let observed_before=super::observe::mark(&self.state);
        self.state.fault_selection=Some(selection.clone());
        self.state.attempted_action=Some(action);
        self.state.pending_selection=None;
        // Every commit path restores exactly the continuation the selection suspended.
        self.state.phase=selection.resume.phase;
        if super::cards::watcher::modal(selection.operation){
            self.state.pending.push_front(Effect{source:parent_source.clone(),target:Some(Actor::Player),kind:EffectKind::Watcher(super::cards::watcher::WatcherEffect::CommitSelection{selection:selection.clone(),next:0})});
        } else if selection.operation==SelectionOperation::Retain {
            let SelectionParent::EndTurn{turn}=selection.parent else{unreachable!("retain selection preflight requires EndTurn parent")};
            let mut retained=std::collections::BTreeSet::new();
            for selected in &selection.selected {
                let Some(card)=self.state.piles.hand.iter().find(|card|card.handle()==*selected) else{
                    super::model::mark_fault(&mut self.state,FaultKind::Invariant,"accepted retain candidate left the hand after preflight".into());
                    return Err(retained_fault(&self.state));
                };
                if card.full().is_some_and(|live|!live.local.ethereal){retained.insert(selected.clone());}
            }
            // The choice adds to this turn's set from any other retain owner.
            if let Some(existing)=self.state.temporary_retain.as_ref(){retained.extend(existing.cards.iter().cloned());}
            self.state.temporary_retain=Some(super::model::TemporaryRetain{turn,cards:retained});
        } else {
        for selected in &selection.selected {
            if selection.operation==SelectionOperation::Upgrade {
                let instance=match selected.as_str().parse(){Ok(instance)=>instance,Err(_)=>{
                    super::model::mark_fault(&mut self.state,FaultKind::Invariant,"accepted upgrade selection identity is not numeric".into());
                    return Err(retained_fault(&self.state))
                }};
                self.state.pending.push_front(Effect{source:parent_source.clone(),target:None,
                    kind:EffectKind::Ironclad(IroncladEffect::UpgradeCard{instance:CardInstanceId(instance)})});
                continue;
            }
            if selection.operation==SelectionOperation::HologramRetrieve {
                super::piles::retrieve_ordinary_from_discard(&mut self.state,selected).map_err(|_|crate::run::RunError::InvalidAction)?;continue
            }
            if selection.operation==SelectionOperation::SeekRetrieve {
                super::piles::move_draw_card(&mut self.state,selected,CardDestination::Hand,super::knowledge::Removal::Grid).map_err(|_|crate::run::RunError::InvalidAction)?;continue
            }
            if selection.operation==SelectionOperation::Recycle {
                if let Err(error)=super::piles::recycle_hand_card(&mut self.state,&parent_source,selected){
                    retain_error(&mut self.state,error);return Err(retained_fault(&self.state))
                }continue
            }
            if selection.operation==SelectionOperation::RetrieveMemories {
                match super::piles::retrieve_from_discard(&mut self.state,selected) {
                    Ok(_) => continue,
                    Err(error) => {
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,
                            format!("accepted Liquid Memories retrieval failed: {error:?}"));
                        return Err(retained_fault(&self.state));
                    }
                }
            }
            let Some((mut card,source_zone))=take_owned_card(&mut self.state.piles,selected) else{
                super::model::mark_fault(&mut self.state,FaultKind::Invariant,"accepted selection source disappeared after preflight".into());
                return Err(retained_fault(&self.state))
            };
            if source_zone == 1 {
                super::piles::removed_knowledge(&mut self.state,&card,super::knowledge::Removal::Grid);
                self.state.public.revealed_order.push(selected.clone());
                self.state.public.known_draw.retain(|id|id!=selected);
                self.state.public.known_draw_bottom.retain(|id|id!=selected);
            }
            match selection.operation {
                SelectionOperation::HologramRetrieve|SelectionOperation::SeekRetrieve|SelectionOperation::Recycle=>unreachable!("blue selections use shared pile owners above"),
                SelectionOperation::Topdeck=>super::piles::topdeck_owned_card(&mut self.state,card,selected.clone()),
                SelectionOperation::ReturnFromExhaust=>self.state.piles.hand.push(card),
                SelectionOperation::CopyToHand{copies}=>{
                    let Some(_source)=card.full() else{
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,"Dual Wield source is not a full card".into());
                        return Err(retained_fault(&self.state))
                    };
                    self.state.inactive_cards.push(card);
                    if let Err(error)=super::piles::stat_copy_to_hand_from_owner(&mut self.state,selected,copies){
                        match error {
                            EffectError::Invalid(InputError::Bound(bound)) => retain_error(&mut self.state, InputError::Bound(bound).into()),
                            _ => super::model::mark_fault(&mut self.state, FaultKind::Invariant, format!("Dual Wield copy insertion failed: {error:?}")),
                        }
                        return Err(retained_fault(&self.state))
                    }
                },
                SelectionOperation::NightmareCapture=>{
                    let Some(_source)=card.full() else{
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,"Nightmare selected source is not a full card".into());
                        return Err(retained_fault(&self.state))
                    };
                    let SelectionParent::Card(owner)=&selection.parent else{unreachable!("Nightmare preflight requires a card owner")};
                    self.state.piles.hand.push(card);
                    if let Err(error)=super::cards::capture_silent_nightmare_template_from_owner(&mut self.state,owner.clone(),selected){
                        match error {
                            InputError::Bound(bound) => retain_error(&mut self.state, InputError::Bound(bound).into()),
                            _ => super::model::mark_fault(&mut self.state, FaultKind::Invariant, format!("accepted Nightmare capture failed: {error:?}")),
                        }
                        return Err(retained_fault(&self.state))
                    }
                },
                SelectionOperation::Setup=>if let Err(error)=super::cards::apply_setup_move(&mut self.state,card,selected){
                    super::model::mark_fault(&mut self.state,FaultKind::Invariant,format!("accepted Setup movement failed: {error:?}"));
                    return Err(retained_fault(&self.state))
                },
                SelectionOperation::Bottomdeck=>{
                    if let Some(live)=card.full_mut(){super::cards::apply_forethought_free_play(&self.state,live);}
                    super::piles::bottomdeck_owned_card(&mut self.state,card,selected.clone());
                },
                SelectionOperation::Move(disposition)=>match disposition {
                    SelectionDisposition::Hand => self.state.piles.hand.push(card),
                    SelectionDisposition::Discard => {
                        let manual_silent_discard = selection.source_zone == SelectionSourceZone::Hand
                            && match (&selection.parent, self.state.in_play.as_ref()) {
                                (SelectionParent::Card(parent), Some(owner)) if &owner.handle() == parent =>
                                    owner.full().is_some_and(|card|
                                        matches!(card.id, crate::content::CardId::DaggerThrow | crate::content::CardId::Survivor | crate::content::CardId::Acrobatics | crate::content::CardId::Prepared | crate::content::CardId::Concentrate)),
                                (SelectionParent::Power{id,..},None) if id.0=="tools_of_the_trade"=>true,
                                (SelectionParent::Potion{id:crate::content::PotionId::GamblersBrew,..},None)=>true,
                                (SelectionParent::Relic(crate::content::RelicId::GamblingChip),None)=>true,
                                _ => false,
                            };
                        if let Err(error) = super::piles::discard_committed_selection_card(&mut self.state, card,
                            manual_silent_discard) {
                            super::model::mark_fault(&mut self.state, FaultKind::Invariant,
                                format!("accepted selected discard callback failed: {error:?}"));
                            return Err(retained_fault(&self.state));
                        }
                    },
                    SelectionDisposition::Exhaust => if let Err(error)=super::piles::exhaust_owned_card(&mut self.state,card){
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,format!("accepted selected exhaust failed: {error:?}"));
                        return Err(retained_fault(&self.state))
                    },
                    SelectionDisposition::DrawTop => super::piles::topdeck_owned_card(&mut self.state,card,selected.clone()),
                },
                SelectionOperation::Scry|SelectionOperation::MeditateReturn=>unreachable!("Watcher selection uses its retained cursor"),
                SelectionOperation::Upgrade=>unreachable!("upgrade handled before moving card"),
                SelectionOperation::Retain=>unreachable!("retain handled without moving card"),
                SelectionOperation::RetrieveMemories=>unreachable!("retrieval handled before source-card movement"),
                SelectionOperation::Omniscience=>{
                    if card.full().is_none(){
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,"Omniscience selected a non-full card".into());
                        return Err(retained_fault(&self.state))
                    }
                    // Both queue items are random-target: each picks its live target when it is
                    // dequeued, not here (source-check-dead-target-v1).
                    let child=card.handle();
                    if self.state.queued_autoplay.insert(child.clone(),card).is_some(){
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,"Omniscience selected card already queued".into());
                        return Err(retained_fault(&self.state))
                    }
                    let queued=Effect{source:parent_source.clone(),target:Some(Actor::Player),kind:EffectKind::Watcher(
                        super::cards::watcher::WatcherEffect::OmnisciencePlay{child,energy_on_use:-1,cancelled:false})};
                    if let Err(error)=super::cards::ironclad::autoplay::queue_immediate_repeat(&mut self.state,&parent_source,queued){
                        super::model::mark_fault(&mut self.state,FaultKind::Invariant,format!("Omniscience queue insertion failed: {error:?}"));
                        return Err(retained_fault(&self.state))
                    }
                },
            }
        }
        super::piles::refresh_hand_values(&mut self.state);
        if matches!(selection.parent,SelectionParent::Potion{id:crate::content::PotionId::GamblersBrew,..}
            |SelectionParent::Relic(crate::content::RelicId::GamblingChip))
            &&!selection.selected.is_empty(){
            super::enemies::act2::bottom(&mut self.state,Effect{source:parent_source.clone(),target:Some(Actor::Player),
                kind:EffectKind::Draw(selection.selected.len() as i32)});
        }
        }
        super::observe::changes(&self.state,observed_before,&parent_source);
        let transition = resolve_from(&mut self.state,selection.resume.marks);
        self.refresh_legacy_cache();
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        self.state.fault_selection = None;
        self.state.attempted_action = None;
        match transition.status {
            TransitionStatus::Decision | TransitionStatus::Terminal => Ok(()),
            TransitionStatus::Fault => {
                super::model::mark_fault(&mut self.state,FaultKind::Invariant,"accepted selection resolver fault omitted retained fault".into());
                Err(retained_fault(&self.state))
            },
            TransitionStatus::Selection => Ok(()),
        }
    }

    /// Player-entitled full projection, with target ids added without modifying
    /// the legacy public-view schema.
    #[cfg(test)]
    pub(crate) fn validate_runtime_for_test(&self) -> Result<(), InputError> {
        validate_runtime(&self.state)
    }

    #[cfg(test)]
    pub(crate) fn state_mut_for_test(&mut self)->&mut State{&mut self.state}
    /// spire-3zm diagnostics (search tests only): give the player a full power at `amount` (replacing it).
    #[cfg(feature = "m34-diagnostics")]
    pub(crate) fn diagnostic_set_player_power(&mut self, id: &'static str, amount: i32) {
        self.state.player_full_powers.retain(|p| p.id.0 != id);
        self.state.player_full_powers.push(FullPowerEntry { id: FullPowerId(id), state: PowerState { amount, skip_first: false, monster_source_grace: false } });
    }
    /// spire-k79 diagnostics (search heap tests only): issued identities and retired (inactive) owned cards.
    #[cfg(feature = "m34-diagnostics")]
    pub(crate) fn diagnostic_card_census(&self) -> (usize, usize) { (self.state.card_ids_issued.len(), self.state.inactive_cards.len()) }
    /// spire-3zm diagnostics: set enemy `index`'s HP (capped at its maximum) and Block.
    #[cfg(feature = "m34-diagnostics")]
    pub(crate) fn diagnostic_set_enemy_hp_and_block(&mut self, index: usize, hp: i32, block: i32) {
        if let Some(e) = self.state.enemies.get_mut(index) { (e.hp, e.block) = (hp.min(e.max_hp), block); }
    }
    /// The one combat-level ascension (M29a2 owner).
    pub(crate) fn ascension(&self)->u8{self.state.ascension}
    /// Each enemy's species and damage bases (tests: Run-level routing checks).
    #[cfg(test)]
    pub(crate) fn damage_bases_for_test(&self)->Vec<(crate::content::EnemyId,std::collections::BTreeMap<FullIntentId,i32>)>{
        self.state.enemies.iter().filter_map(|e|match e.enemy_id{ActorEnemyId::Full(id)=>Some((id,e.full_damage_entries.iter().map(|(intent,entry)|(*intent,entry.base)).collect())),_=>None}).collect()
    }

    #[cfg(test)]
    pub(crate) fn queue_relic_work_for_test(&mut self,work:crate::items::RelicHookWork)->Result<(),EffectError>{
        super::effects::queue_relic_work(&mut self.state,work)
    }

    #[cfg(test)]
    pub(crate) fn exhaust_card_for_test(&mut self,instance:CardInstanceId)->bool{
        let Some(card)=self.state.piles.hand.iter_mut().find(|owned|owned.full().is_some_and(|live|live.instance==instance))
            .and_then(super::model::OwnedCard::full_mut) else{return false};
        card.local.exhaust_on_finish=true;true
    }

    /// Full internal State Debug text for the default-off M27 replay harness.
    #[cfg(feature = "m27-diagnostics")]
    pub fn m27_state_debug(&self) -> String { format!("{:?}", self.state) }

    /// Bottled relic links carried by the combat's item context (M34a a4 public marker).
    pub(crate) fn bottled_cards(&self) -> Vec<(crate::content::RelicId, u64)> {
        self.state.item_context.as_ref().map_or_else(Vec::new, |items| items.bottled_cards())
    }

    pub fn public_full(&self) -> Result<CombatPublic, crate::run::RunError> {
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if !self.state.full_runtime { return Err(crate::run::RunError::InvalidAction); }
        if self.state.phase == Phase::Selection {
            validate_runtime(&self.state).map_err(|_| crate::run::RunError::InvalidAction)?;
        } else {
            super::view::ready(&self.state).map_err(|_| crate::run::RunError::InvalidAction)?;
        }
        let public_rules=super::view::public_rules(&self.state);
        let cards = |pile: &[OwnedCard]| -> Result<Vec<LiveCardView>, crate::run::RunError> {
            pile.iter().map(|card| card.full().map(|live| super::view::live_card_view(&self.state,live))
                .ok_or(crate::run::RunError::InvalidAction)).collect()
        };
        let card_view=|id:&CardHandle|->Result<LiveCardView,crate::run::RunError>{
            self.state.piles.all(self.state.in_play.as_ref()).find(|owned|owned.handle()==*id)
                .and_then(OwnedCard::full).map(|live|super::view::live_card_view(&self.state,live)).ok_or(crate::run::RunError::InvalidAction)
        };
        let selection = if let Some(pending) = &self.state.pending_selection {
            let candidates = pending.candidates.iter().map(|id| self.state.piles.all(self.state.in_play.as_ref())
                .find(|card| card.handle() == *id).and_then(OwnedCard::full)
                .map(|live| super::view::live_card_view(&self.state,live)).ok_or(crate::run::RunError::InvalidAction))
                .collect::<Result<Vec<_>, _>>()?;
            let selected = pending.selected.iter().map(|id| id.as_str().parse::<u64>()
                .map(CardInstanceId).map_err(|_| crate::run::RunError::InvalidAction)).collect::<Result<Vec<_>, _>>()?;
            Some(SelectionView { parent:pending.parent.clone(),candidates, required: pending.minimum, selected, disposition: pending.disposition,operation:pending.operation,
                source_zone:pending.source_zone,minimum:pending.minimum,maximum:pending.maximum })
        } else { None };
        let mut known_draw=Vec::new();
        if public_rules.reveal_draw_order {
            for (offset,card) in self.state.piles.draw.iter().rev().enumerate(){
                known_draw.push(super::view::KnownDrawCardView{card:card_view(&card.handle())?,from_top:true,offset});
            }
        }else{
            for (offset,id) in self.state.public.known_draw.iter().enumerate(){known_draw.push(super::view::KnownDrawCardView{card:card_view(id)?,from_top:true,offset});}
            for (offset,id) in self.state.public.known_draw_bottom.iter().enumerate(){
                known_draw.push(super::view::KnownDrawCardView{card:card_view(id)?,from_top:false,offset});
            }
        }
        let known_instances=known_draw.iter().map(|known|known.card.instance).collect::<std::collections::BTreeSet<_>>();
        // Published (Standard draw rows) only where the profile maintains public knowledge (final review M7).
        let draw_unknown=if self.state.knowledge.maintained{
            let mut draw_unknown=cards(&self.state.piles.draw)?.into_iter().filter(|card|!known_instances.contains(&card.instance)).collect::<Vec<_>>();
            if draw_unknown.len()+known_instances.len()!=self.state.piles.draw.len(){return Err(crate::run::RunError::InvalidAction)}
            draw_unknown.sort_by(super::view::canonical_card_order);
            draw_unknown
        }else{vec![]};
        let playing_cards=self.state.in_play.iter()
            .map(|card|card.full().map(|live|super::view::live_card_view(&self.state,live)).ok_or(crate::run::RunError::InvalidAction))
            .collect::<Result<Vec<_>,_>>()?;
        let selection_resume_phase=if self.state.phase==Phase::Selection {
            self.state.pending_selection.as_ref().map(|selection|selection.resume.phase)
                .or_else(||self.state.watcher.stance_choice.as_ref().map(|choice|choice.resume_phase))
                .or_else(||self.state.silent.card_offer.as_ref().map(|offer|offer.resume))
        }else{None};
        Ok(CombatPublic { mantra_gained:(super::cards::watcher::active(&self.state)||self.state.character.mantra_gained>0).then_some(self.state.character.mantra_gained),
            phase:self.state.phase,selection_resume_phase,
            previous_card_type:(super::cards::watcher::active(&self.state)&&self.state.item_context.as_ref().is_some_and(|items|items.m25_profile())).then(||self.state.played_card_types.last().copied()).flatten(),stance_choice:self.state.watcher.stance_choice.as_ref().map(|c|super::view::StanceChoiceView{options:c.options.clone()}),card_offer:self.state.silent.card_offer.as_ref().map(|offer|super::view::CombatCardOfferView{cards:offer.cards.clone(),optional:offer.optional}),content_id: self.state.content_id.clone(), turn: self.state.turn,
            played_powers:cards(&self.state.played_powers)?,
            playing_cards,
            stasis:self.state.stasis.iter().map(|(orb,card)|card.full().map(|live|super::view::StasisCardView{orb:orb.clone(),card:super::view::live_card_view(&self.state,live)}).ok_or(crate::run::RunError::InvalidAction)).collect::<Result<Vec<_>,_>>()?,
            player: super::view::full_player(&self.state)?, enemies: super::view::full_enemies(&self.state,public_rules.hide_intents),
            inventory: self.state.item_context.as_ref().map(|items| super::view::CombatInventoryView {
                relic_counters: if items.complete_items() {
                    crate::items::standard_visible_counters(items.relics(), items.counters())
                } else {
                    crate::items::visible_counters(items.counters())
                },
                relics: items.relics().to_vec(), potions: items.potions().to_vec() }),
            character: super::view::CharacterCombatView { stance: self.state.character.stance,
                orbs: self.state.character.orb_slots.iter().map(|orb|orb.map(|orb|orb.kind)).collect(),
                orb_dark_damage:self.state.character.orb_slots.iter().map(|orb|orb.and_then(|orb|orb.dark_damage)).collect(), focus: self.state.character.focus },
            hand: cards(&self.state.piles.hand)?, draw_count: self.state.piles.draw.len(),
            discard: cards(&self.state.piles.discard)?, exhaust: cards(&self.state.piles.exhaust)?,
            outcome: self.state.outcome, hp_before_healing: self.state.hp_before_healing,
            hp_after_cleanup: self.state.hp_after_cleanup,
            targets: self.state.enemies.iter().enumerate().map(|(i, e)|
             (TargetId((i + 1) as u64), e.life==ActorLife::Active&&e.hp > 0)).collect(), selection,
             known_draw,draw_unknown,encounter_facing:super::view::encounter_facing(&self.state).map_err(|_|crate::run::RunError::InvalidAction)? })
    }

    /// Read-only resource bridge for the owning Run, including a retained
    /// resolver fault after a durable max-HP checkpoint.
    pub(crate) fn max_hp_for_run(&self)->i32 { self.state.player.max_hp }

    /// Export the settled full-combat state for a native run owner. This does
    /// not apply rewards or mutate/consume the combat checkpoint.
    /// Explicit entry-only currency attachment. Existing combats without thieves
    /// keep currency in Run; thief fights transfer its live value to this owner.
    pub(crate) fn set_thief_gold_for_entry(&mut self,gold:u32)->Result<(),InputError>{
        if self.state.thief_gold.is_some(){super::enemies::act1::thieves::initialize_gold(&mut self.state,gold)}else{Ok(())}
    }
    pub fn current_combat_gold(&self)->Option<u32>{super::enemies::act1::thieves::current_gold(&self.state)}
    pub fn stolen_gold_rewards(&self)->Vec<u32>{super::enemies::act1::thieves::stolen_gold_rewards(&self.state).iter().map(|receipt|receipt.amount).collect()}
    pub fn combat_mugged(&self)->bool{super::enemies::act1::thieves::mugged(&self.state)}
    /// M41: the combat's outcome once it has one (equal to `public_full().outcome` whenever that view builds).
    pub(crate) fn outcome(&self)->Option<Outcome>{self.state.outcome}
    pub fn all_enemies_escaped(&self)->bool{super::enemies::act1::thieves::all_escaped(&self.state)}
    pub fn exit(&self) -> Result<CombatExit, crate::run::RunError> {
        if self.state.fault.is_some() { return Err(retained_fault(&self.state)); }
        if !self.state.full_runtime { return Err(crate::run::RunError::InvalidAction); }
        let outcome = self.state.outcome.ok_or(crate::run::RunError::InvalidAction)?;
        let export = |pile: &[OwnedCard]| -> Result<Vec<super::card_state::LiveCard>, crate::run::RunError> {
            pile.iter().map(|card| card.full().cloned().ok_or(crate::run::RunError::Unsupported(
                "legacy card in full combat exit"))).collect()
        };
        let in_play = self.state.in_play.as_ref().map(|card| card.full().cloned()
            .ok_or(crate::run::RunError::Unsupported("legacy in-play card in full combat exit")))
            .transpose()?;
        let queued_autoplay=self.state.queued_autoplay.values().map(|child|child.full().cloned().ok_or(crate::run::RunError::Unsupported("legacy queued autoplay child in combat exit"))).collect::<Result<Vec<_>,_>>()?;
        Ok(CombatExit { hp: self.state.player.hp, max_hp: self.state.player.max_hp,
            played_powers:export(&self.state.played_powers)?,
            play_frames:vec![],
            queued_autoplay,
            stasis:self.state.stasis.values().map(|card|card.full().cloned().ok_or(crate::run::RunError::InvalidAction)).collect::<Result<Vec<_>,_>>()?,
            block: self.state.player.block, energy: self.state.player.energy, outcome,
            item_context: self.state.item_context.clone(),
            hand: export(&self.state.piles.hand)?, draw: export(&self.state.piles.draw)?,
            discard: export(&self.state.piles.discard)?, exhaust: export(&self.state.piles.exhaust)?, in_play,
            inactive_cards:export(&self.state.inactive_cards)? })
    }

    pub fn new(scenario: &Scenario) -> Result<Self, InputError> {
        validate_scenario(scenario)?;
        Ok(Self::build(scenario, false))
    }

    fn build(scenario: &Scenario, full_runtime: bool) -> Self {
        // Only borrow until validation succeeds; no stream is sampled or normalized.
        let enemies = scenario.enemies.iter().map(|e| {
            let damage_entries = base_damage(e.enemy_id);
            let intent_damage = damage_entries.get(&e.intent_id).map(|d| d.output);
            EnemyState { instance_id: e.instance_id.clone(), enemy_id: ActorEnemyId::Legacy(e.enemy_id),
                hp: e.hp, max_hp: e.max_hp, block: e.block, powers: e.powers.clone(),
                full_powers: vec![], intent_id: ActorIntentId::Legacy(e.intent_id),
                move_history: e.move_history.iter().copied().map(ActorIntentId::Legacy).collect(),
                selected_move: ActorIntentId::Legacy(e.intent_id), damage_entries,
                full_damage_entries: BTreeMap::new(), full_ai_rng: None, full_memory: None, intent_damage,
                life: super::ActorLife::Active }
        }).collect();
        let piles = OwnedPiles::from_legacy(&scenario.piles);
        let issued = owned_cards(&piles, None).map(OwnedCard::handle).collect();
        Self { legacy_cache: scenario.piles.clone(), state: State { content_id: CONTENT_ID.into(), phase: Phase::Decision, turn: 1,
            player: scenario.player.clone(), enemies, piles,
            card_ids_issued: issued,
            rng: scenario.rng.clone(), pending: VecDeque::new(), current: None, in_play: None,
             resolved_effects: 0, public: PublicKnowledge { revealed_order: vec![],known_draw:vec![],known_draw_bottom:vec![] },
            outcome: None, fault: None, hp_before_healing: None, hp_after_cleanup: None, full_runtime, ascension: 0,
            pending_selection: None, temporary_retain:None,nightmare_templates:vec![],next_nightmare_installation_id:1,hook_events: vec![], attempted_action: None,
             fault_selection: None, player_full_powers: vec![], item_context: None,
              character: super::characters::CharacterState::for_character(crate::content::Character::Ironclad),
                 card_rng: None, replacement_progress: None, actor_slots:BTreeMap::new(),facing:None,spawn_ordinals:BTreeMap::new(),spawn_progress:None,stasis:BTreeMap::new(),permanent_gains:vec![],next_permanent_gain:1,played_powers:vec![],played_card_types:vec![],inactive_cards:vec![],play_frames:vec![],play_context:None,queued_autoplay:BTreeMap::new(),pending_time_warp:None,extra_turn_pending:false,damage_events_this_combat:0,silent:Default::default(),combust:None,thief_gold:None,colorless:Default::default(),defect:Default::default(),watcher:Default::default(),knowledge:Default::default(),public_target_plays:Default::default() } }
    }

    fn build_full(setup: super::model::FullCombatSetup, rng: super::model::CombatRng) -> Self {
        let ascension = setup.enemies.first().map_or(0, |enemy| enemy.ascension);
        let damage_bases = setup.enemy_damage_bases;
        let facing=if setup.player_powers.iter().any(|p|p.id.0=="surrounded"){Some(super::PlayerFacing::Left)}else{None};
        let enemies:Vec<_> = setup.enemies.into_iter().enumerate().map(|(slot, e)| {
            let mut full_damage_entries = supported_full_damage(e.enemy_id, e.ascension);
            for ((_,intent),base) in damage_bases.iter().filter(|((owner,_),_)|*owner==slot as u32){
                full_damage_entries.insert(*intent,DamageEntry{base:*base,output:*base});
            }
            let intent_damage = full_damage_entries.get(&e.intent).map(|d| d.output);
            EnemyState { instance_id: e.instance_id, enemy_id: ActorEnemyId::Full(e.enemy_id),
                hp: e.hp, max_hp: e.max_hp, block: e.block, powers: vec![], full_powers: e.powers,
                intent_id: ActorIntentId::Full(e.intent.clone()),
                move_history: vec![ActorIntentId::Full(e.intent.clone())], selected_move: ActorIntentId::Full(e.intent),
                damage_entries: BTreeMap::new(), full_damage_entries,
                full_ai_rng: Some(e.ai_rng),
                full_memory: e.initial_memory.or_else(||super::enemies::EnemyMemory::for_profile(e.enemy_id, e.ascension, e.profile).ok()), intent_damage,
                life: super::ActorLife::Active }
        }).collect();
        let actor_slots=super::enemies::act2::spawn::initial_slots(&enemies);
        let mut character=super::characters::CharacterState::for_character(setup.character);
        character.focus=setup.player_powers.iter().find(|p|p.id.0=="focus").map_or(0,|p|p.state.amount);
        let player_full_powers=setup.player_powers.into_iter().filter(|p|p.id.0!="focus").collect();
        Self { legacy_cache: Piles { hand: vec![], draw: vec![], discard: vec![], exhaust: vec![] },
            state: State { content_id: CONTENT_ID.into(), phase: Phase::Decision, turn: 1,
                player: setup.player, enemies, piles: OwnedPiles::default(), card_ids_issued: Default::default(),
                rng, pending: VecDeque::new(), current: None, in_play: None, resolved_effects: 0,
                 public: PublicKnowledge { revealed_order: vec![],known_draw:vec![],known_draw_bottom:vec![] }, outcome: None, fault: None,
                hp_before_healing: None, hp_after_cleanup: None, full_runtime: true, ascension, pending_selection: None,temporary_retain:None,nightmare_templates:vec![],next_nightmare_installation_id:1,
                hook_events: vec![], attempted_action: None, fault_selection: None,
                player_full_powers, item_context: None,
                character,
                   card_rng: Some(setup.card_rng), replacement_progress: None,actor_slots,facing,spawn_ordinals:BTreeMap::new(),spawn_progress:None,stasis:BTreeMap::new(),permanent_gains:vec![],next_permanent_gain:1,played_powers:vec![],played_card_types:vec![],inactive_cards:vec![],play_frames:vec![],play_context:None,queued_autoplay:BTreeMap::new(),pending_time_warp:None,extra_turn_pending:false,damage_events_this_combat:0,silent:Default::default(),combust:None,thief_gold:None,colorless:Default::default(),defect:Default::default(),watcher:Default::default(),knowledge:Default::default(),public_target_plays:Default::default() } }
    }

    pub(super) fn refresh_legacy_cache(&mut self) {
        if let Some(piles) = self.state.piles.legacy_projection() { self.legacy_cache = piles; }
    }
}

fn target_required(state: &State, card: &CardHandle) -> bool {
    state.piles.hand.iter().find(|c| c.handle() == *card)
        .and_then(|c| c.legacy().map(|legacy| legacy.card_id)
            .or_else(|| c.full().and_then(|full| super::card_state::legacy_kind(full.id))))
        .map_or(false, |kind| matches!(kind, CardKind::Strike | CardKind::Bash))
}

fn take_owned_card(piles: &mut OwnedPiles, handle: &CardHandle) -> Option<(OwnedCard, u8)> {
    for (zone, pile) in [&mut piles.hand, &mut piles.draw, &mut piles.discard, &mut piles.exhaust].into_iter().enumerate() {
        if let Some(index) = pile.iter().position(|card| card.handle() == *handle) {
            return Some((pile.remove(index), zone as u8));
        }
    }
    None
}

pub(super) fn retained_fault(state: &State) -> crate::run::RunError {
    let native = super::model::CombatFault {
        record: state.fault.as_ref().expect("retained fault requested only for faulted state").clone(),
        current: state.current.clone(), pending: state.pending.clone(),
        attempted_action: state.attempted_action.clone(),
        selection: state.pending_selection.clone().or_else(|| state.fault_selection.clone()),
        spawn_progress:state.spawn_progress.as_ref().map(|p|super::EnemySpawnDiagnostics{request:p.request.clone(),ordinal:p.ordinal,prepared_child:p.prepared_child.as_ref().map(|e|e.instance_id.clone()),constructor_cursor:p.constructor_rng.word_index(),latest_child_cursor:p.latest_child_rng.word_index()}),
        replacement_progress: state.replacement_progress.as_ref().map(|progress|
            super::model::EnemyReplacementDiagnostics {
                parent: progress.parent.clone(), next_child: progress.next_child,
                prepared_children: progress.prepared.iter()
                    .map(|enemy| enemy.instance_id.clone()).collect(),
                latest_child_cursor: progress.latest_child_rng.as_ref()
                    .map(super::rng::StreamState::word_index),
            }),
    };
    crate::run::RunError::Faulted(crate::run::RunFault {
        kind: crate::run::RunFaultKind::Combat(Box::new(native)),
        checkpoint: "combat.runtime", committed_events: Vec::new(),
    })
}

/// Distilled Chaos custody belongs to the use, not to the slot's current contents: a burst
/// Alchemize may refill the emptied slot. Where the profile records potion uses, the slot must
/// still hold Distilled Chaos (the pre-commit preflight) or be the recorded Distilled Chaos use.
/// Untracked profiles have no use record, so any valid slot is accepted there.
fn distilled_chaos_use_slot(state:&State,slot:usize)->bool{
    use crate::content::PotionId::DistilledChaos;
    valid_potion_slot(state,slot)&&state.item_context.as_ref().is_some_and(|items|slot<items.potions().len()
        &&match items.recorded_potion_use(){
            Some(used)=>items.potions()[slot]==Some(DistilledChaos)||used==Some((slot,DistilledChaos)),
            None=>true,
        })
}

/// A potion slot exists iff it is inside the live inventory (M31 design §6.3; source TopPanel and
/// PotionPopUp read the live slots). G2: Potion Belt ownership is not consulted, so a slot kept after
/// the Belt is lost stays usable. Profiles that are neither shared-generated nor Complete keep their
/// three-slot ceiling.
pub(super) fn valid_potion_slot(state:&State,slot:usize)->bool{
    match state.item_context.as_ref() {
        Some(items)=>slot<items.potions().len()&&(slot<3||items.shared_generated_profile()||items.complete_items()),
        None=>slot<3,
    }
}

fn validate_powers(powers: &[PowerEntry], enemy: Option<EnemyKind>, state: &State, actor: &Actor) -> Result<(), InputError> {
    let mut seen = BTreeSet::new();
    for entry in powers {
        require(seen.insert(entry.id), "duplicate power")?;
        let p = &entry.state;
        // A full reduction leaves the object at zero until its front-queued removal.
        let removing = removing_power(state, actor, entry.id.as_str());
        let signed = state.full_runtime && entry.id == PowerId::Strength;
        require((if signed { p.amount != 0 && p.amount >= -999 } else { p.amount > 0 })
            || (p.amount == 0 && removing), "power amount or pending removal")?;
        match entry.id {
            PowerId::Strength => require(p.amount <= 999 && !p.skip_first && !p.monster_source_grace, "Strength bounds/flags")?,
            PowerId::Ritual => require(enemy == Some(EnemyKind::Cultist) && p.amount % 3 == 0
                && !p.monster_source_grace, "Ritual owner/amount/flags")?,
            PowerId::Vulnerable => require(!p.skip_first, "Vulnerable flags")?,
        }
    }
    Ok(())
}

fn validate_actor(actor: &Actor, state: &State) -> Result<(), InputError> {
    require(match actor { Actor::Player => true, Actor::Enemy(id) => state.enemies.iter().any(|e| &e.instance_id == id) }, "effect actor owner")
}

/// Captured card and normal potion damage can exceed the ordinary full-runtime ceiling
/// when the receiving enemy owns Slow. Producer-specific checks still apply.
pub(super) fn captured_normal_damage_valid(state: &State, target: &Actor, damage: i32) -> bool {
    damage >= 0 && (damage <= 30_012 || state.full_runtime && matches!(target, Actor::Enemy(owner)
        if state.enemies.iter().any(|enemy| &enemy.instance_id == owner
            && enemy.full_powers.iter().any(|power| power.id.0 == "slow" && power.state.amount > 0))))
}

pub(super) fn wide_slow_damage_valid(state: &State, effect: &Effect, damage: i32) -> bool {
    damage > 30_012 && effect.target.as_ref().is_some_and(|target| captured_normal_damage_valid(state, target, damage))
        && match &effect.source {
            Source::Card(owner) => state.in_play.as_ref().is_some_and(|card| owner == &card.handle())
                || super::piles::owned_full_cards(state).any(|card|
                    card.id == crate::content::CardId::FTL && super::card_state::handle(card.instance) == *owner),
            // Explosive Potion uses a source-less DamageAllEnemiesAction.
            Source::None => true,
            _ => false,
        }
}

pub(super) fn validate_effect(effect: &Effect, state: &State) -> Result<(), InputError> {
    require(if state.full_runtime { !state.enemies.is_empty() } else { state.enemies.len() == 1 }, "effect enemy count")?;
    match &effect.source {
        Source::None => (),
        Source::Card(id) => require(state.card_ids_issued.contains(id), "effect card owner")?,
        Source::Potion{slot,..}=>require(state.full_runtime&&valid_potion_slot(state,*slot),"potion source belongs to a valid full-combat slot")?,
        Source::Actor(actor) => validate_actor(actor, state)?,
        Source::Relic(id)=>require(state.full_runtime&&state.item_context.as_ref()
            .is_some_and(|items|items.complete_items()&&items.owns_relic(*id)),"relic effect source requires its owned complete item")?,
    }
    if let Some(actor) = &effect.target { validate_actor(actor, state)?; }
    if matches!(&effect.kind, EffectKind::Damage(_)) {
        if let Some(Actor::Enemy(target)) = &effect.target {
            let enemy = state.enemies.iter().find(|enemy| &enemy.instance_id == target)
                .ok_or_else(|| InputError::Invariant("damage target missing".into()))?;
            require((enemy.life==super::ActorLife::Active&&enemy.hp>0)
                ||(enemy.life==super::ActorLife::HalfDead&&matches!(effect.kind,EffectKind::Damage(DamagePayload::Orb(_)))
                    &&super::cards::defect::valid_orb_source(state,&effect.source)),"damage target must be active or a qualified Dark target")?;
        }
    }
    if matches!(&effect.kind, EffectKind::Damage(_) | EffectKind::GainBlock(_)
        | EffectKind::ApplyPower { .. } | EffectKind::ReducePower { .. } | EffectKind::RemovePower(_)
        | EffectKind::ApplyFullPower { .. } | EffectKind::ReduceFullPower { .. } | EffectKind::RemoveFullPower(_)
        | EffectKind::Catalyst) {
        require(effect.target.is_some(), "targeted payload requires an actor")?;
    }
    if matches!(&effect.kind, EffectKind::ApplyPower { id: PowerId::Ritual, .. }
        | EffectKind::ReducePower { id: PowerId::Ritual, .. } | EffectKind::RemovePower(PowerId::Ritual)) {
        let cultist_target = match &effect.target {
            Some(Actor::Enemy(id)) => state.enemies.iter().any(|e| &e.instance_id == id && e.enemy_id == EnemyKind::Cultist),
            _ => false,
        };
        require(cultist_target, "Ritual payload owner")?;
    }
    match &effect.kind {
        EffectKind::DeferredBound(_) => require(state.full_runtime && effect.target.is_none()
            && matches!((&effect.source, &state.in_play), (Source::Card(owner), Some(card))
                if *owner == card.handle()), "deferred numeric bound requires the accepted card owner")?,
        EffectKind::OpeningHand{count}=>require(state.full_runtime&&*count<=10
            &&(state.phase==Phase::PlayerStart||state.phase==Phase::Selection&&state.silent.card_offer.is_some())
            &&state.item_context.as_ref().is_some_and(|i|i.m21_profile()||i.complete_items()),"M21/M27 owned opening continuation")?,
        EffectKind::Watcher(work)=>super::cards::watcher::validate(state,effect,work)?,
        EffectKind::Thief(kind)=>super::enemies::act1::thieves::validate_effect(state,effect,kind)?,
        EffectKind::Damage(DamagePayload::CorpseExplosion{owner,amount})=>require(state.full_runtime&&*amount>=0&&effect.source==Source::None
            &&matches!(effect.target,Some(Actor::Enemy(_)))&&state.enemies.iter().any(|e|e.instance_id==*owner)
            &&state.hook_events.iter().any(|event|matches!(event.hook,Hook::Death|Hook::HalfDeath)&&event.target==Some(Actor::Enemy(owner.clone()))),"Corpse Explosion retains an actual death callback owner")?,
        EffectKind::Damage(DamagePayload::Fixed(n)) => {
            let maximum = if state.full_runtime { 30_012 } else { 1_515 };
            require((0..=maximum).contains(n) || state.full_runtime && *n >= 0
                && (wide_slow_damage_valid(state, effect, *n)
                    || super::cards::defect::valid_mutable_attack_source(state,&effect.source)
                    || super::cards::watcher::valid_mutable_attack_source(state,&effect.source)
                    || matches!(&effect.source,Source::Relic(_))), "damage payload bounds/producer")?;
        }
        EffectKind::Damage(DamagePayload::Orb(n)) => require((0..=1515).contains(n)||super::cards::defect::valid_orb_source(state,&effect.source), "orb payload bounds/producer")?,
        EffectKind::Damage(DamagePayload::HpLoss(n)) =>
            require(state.full_runtime && ((0..=999).contains(n)
                ||*n==99_999&&effect.target==Some(Actor::Player)&&effect.source==Source::Actor(Actor::Player)
                    &&state.item_context.as_ref().is_some_and(|items|items.m25_cards())
                    &&state.player_full_powers.iter().any(|power|power.id.0=="blasphemer"&&power.state.amount>0)),
                "HP_LOSS mode/bounds/Blasphemer owner")?,
        EffectKind::Damage(DamagePayload::PoisonTickHpLoss { owner, amount }) => {
            let retained_owner=matches!((&effect.source,&effect.target),
                (Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&source==owner
                    &&state.enemies.iter().any(|enemy|&enemy.instance_id==owner
                        &&enemy.life==ActorLife::Active&&enemy.hp>0));
            require(state.full_runtime && *amount>0 && retained_owner,
                "Poison tick HP_LOSS requires its retained live owner and captured positive amount")?;
        },
        EffectKind::Damage(DamagePayload::Thorns(n)) => {
            require(state.full_runtime && (0..=1515).contains(n), "THORNS payload mode/bounds")?;
            let burn = match &effect.source {
                Source::Card(owner) => state.piles.hand.iter().any(|card| card.handle()==*owner
                    && card.full().is_some_and(|c| c.id==crate::content::CardId::Burn)),
                _=>false,
            };
            require((burn && effect.target==Some(Actor::Player))
                || (*n==2&&effect.target==Some(Actor::Player)&&super::cards::curses::sourced_from(state,&effect.source,crate::content::CardId::Decay))
                || (matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.enemies.iter().any(|e|&e.instance_id==owner&&match e.enemy_id{ActorEnemyId::Full(crate::content::EnemyId::Spiker)=>e.full_powers.iter().any(|p|p.id.0=="thorns"),ActorEnemyId::Full(crate::content::EnemyId::Exploder)=>e.intent_id.as_str()=="exploder_explode",_=>false}))&&effect.target==Some(Actor::Player))
                || (matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.enemies.iter().any(|e|&e.instance_id==owner&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireGrowth)))&&effect.target==Some(Actor::Player)&&state.player_full_powers.iter().any(|p|p.id.0=="constricted"&&p.state.amount==*n))
                || (matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.enemies.iter().any(|e|&e.instance_id==owner&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Guardian)&&e.full_powers.iter().any(|p|p.id.0=="sharp_hide")))&&effect.target==Some(Actor::Player))
                || (matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.enemies.iter().any(|enemy|&enemy.instance_id==owner&&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::CorruptHeart)&&enemy.full_powers.iter().any(|power|power.id.0=="beat_of_death"&&power.state.amount==*n)))&&effect.target==Some(Actor::Player))
                || (effect.source==Source::None&&matches!(&effect.target,Some(Actor::Enemy(owner)) if state.enemies.iter().any(|enemy|&enemy.instance_id==owner&&enemy.life==ActorLife::Active&&enemy.hp>0))
                    &&((state.combust.is_some_and(|power|power.copies>0)&&state.player_full_powers.iter().any(|power|power.id.0=="combust"&&power.state.amount==*n))
                         // FireBreathingPower snapshots its amount when it queues the hit; a later stack (e.g. Mayhem
                         // autoplaying Fire Breathing) only raises the live amount (spire-3xq F2-B).
                         ||state.player_full_powers.iter().any(|power|power.id.0=="fire_breathing"&&(1..=power.state.amount).contains(n)&&effect.source==Source::None)
                         ||(*n==3&&state.item_context.as_ref().is_some_and(|items|items.owns_relic(crate::content::RelicId::CharonsAshes)))))
                || (effect.source==Source::Actor(Actor::Player) && matches!(&effect.target,Some(Actor::Enemy(_))))
                || (matches!(&effect.source,Source::Relic(_))&&matches!(&effect.target,Some(Actor::Player|Actor::Enemy(_)))),
                "THORNS source/target must have a supported native producer")?;
        }
        EffectKind::JuggernautRandomDamage(damage) => require(state.full_runtime
            && (1..=1515).contains(damage)
            && effect.source==Source::Actor(Actor::Player)
            && effect.target.is_none(),
            "Juggernaut random damage requires bounded player-owned full-combat work")?,
        EffectKind::Alchemize{proposal}=>require(state.full_runtime&&effect.target==Some(Actor::Player)
            // M26 §6.2 L: any actual character under the complete capability, its own class pool.
            &&(state.silent.source_character==Some(crate::content::Character::Silent)
                &&state.item_context.as_ref().is_some_and(|items|items.m15_profile())
                ||state.silent.source_character.is_some()&&super::cards::watcher::complete(state))
            &&matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card)) if card.handle()==*owner&&card.full().is_some_and(|card|card.id==crate::content::CardId::Alchemize))
            &&proposal.is_none_or(|id|state.silent.source_character.is_some_and(|character|crate::items::potion_generation::candidates(character,true).is_ok_and(|pool|pool.contains(&id)))),
            "Alchemize retains its real card and eligible proposal")?,
        EffectKind::SmokeEscape=>require(super::smoke::allowed(state)&&effect.target.is_none()
            &&state.item_context.as_ref().is_some_and(|items|items.shared_generated_profile()||items.complete_items())
            &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::SmokeBomb}
                if state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(|id|id.is_none()||*id==Some(crate::content::PotionId::SmokeBomb))),"Smoke escape requires its actual permitted potion owner")?,
        EffectKind::Generate(work)=>super::generation::validate(state,effect,work)?,
        EffectKind::Relic(super::RelicEffect::UpgradeRandomHandCard)=>require(state.full_runtime&&matches!(&effect.source,Source::Relic(_))&&effect.target.is_none(),"random upgrade relic action shape")?,
        EffectKind::Relic(super::RelicEffect::CapEnemyHp{percent})=>require(state.full_runtime&&matches!(&effect.source,Source::Relic(_))&&effect.target.is_none()&&(1..=100).contains(percent),"enemy HP cap relic action percent/target")?,
        EffectKind::Relic(super::RelicEffect::SetRandomHandCardCostZeroThisTurn)=>require(state.full_runtime
            &&effect.source==Source::Relic(crate::content::RelicId::MummifiedHand)&&effect.target.is_none(),"Mummified Hand action shape")?,
        EffectKind::Relic(super::RelicEffect::RemovePlayerDebuffs)=>require(state.full_runtime
            &&effect.source==Source::Relic(crate::content::RelicId::OrangePellets)&&effect.target.is_none(),"Orange Pellets action shape")?,
        EffectKind::Relic(super::RelicEffect::GamblingChipSelect)=>require(state.full_runtime
            &&effect.source==Source::Relic(crate::content::RelicId::GamblingChip)&&effect.target==Some(Actor::Player)
            &&state.item_context.as_ref().is_some_and(|items|items.complete_items()
                &&items.owns_relic(crate::content::RelicId::GamblingChip)&&items.local(crate::content::RelicId::GamblingChip)==1),
            "Gambling Chip selection requires its armed complete relic owner")?,
        EffectKind::Relic(super::RelicEffect::RedSkullCheck)=>require(state.full_runtime
            &&effect.source==Source::None&&effect.target==Some(Actor::Player)
            &&state.item_context.as_ref().is_some_and(|items|items.owns_relic(crate::content::RelicId::RedSkull)),
            "Red Skull check requires its relic owner")?,
        EffectKind::Relic(super::RelicEffect::RetainHand)=>require(state.full_runtime
            &&effect.source==Source::Relic(crate::content::RelicId::RunicPyramid)&&effect.target==Some(Actor::Player)
            &&state.item_context.as_ref().is_some_and(|items|items.complete_items()
                &&items.owns_relic(crate::content::RelicId::RunicPyramid)),
            "Runic Pyramid retain action requires its complete relic owner")?,
        EffectKind::CardOffer{..}|EffectKind::DeliverCardOffer{..}=>super::card_offers::validate_work(state,effect)?,
        EffectKind::Potion(work)=>{
            match work {
                super::PotionEffect::EntropicBrew{character,count}=>require(state.full_runtime&&effect.target==Some(Actor::Player)
                    &&state.silent.source_character==Some(*character)
                    &&state.item_context.as_ref().is_some_and(|items|((items.m15_profile()&&*character==crate::content::Character::Silent)||(items.m20_profile()&&*character==crate::content::Character::Defect)||items.complete_items())&&*count==items.potions().len()&&items.valid_potion_capacity())
                    &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::EntropicBrew} if state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some()),
                    "Entropic Brew retains actual character and live belt owner")?,

                super::PotionEffect::UpgradeHand|super::PotionEffect::RandomizeHandCosts=>{
                    let expected=if matches!(work,super::PotionEffect::UpgradeHand){crate::content::PotionId::BlessingOfTheForge}
                        else{crate::content::PotionId::SneckoOil};
                    require(state.full_runtime&&effect.target==Some(Actor::Player)
                        &&state.item_context.as_ref().is_some_and(|items|items.shared_generated_profile()||items.complete_items())
                        &&matches!(&effect.source,Source::Potion{slot,id} if *id==expected
                            &&state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(|owned|owned.is_none()||*owned==Some(*id))),
                        "generated M15 potion action retains its native source")?;
                }
                super::PotionEffect::GamblersBrewSelectDiscard=>{
                    require(state.full_runtime&&effect.target==Some(Actor::Player)
                        &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::GamblersBrew}
                            if state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(|owned|owned.is_none()||*owned==Some(crate::content::PotionId::GamblersBrew))),
                        "Gambler's Brew selection retains its potion source")?;
                }
                super::PotionEffect::LiquidMemories{requested}=>{
                    require(state.full_runtime&&effect.target==Some(Actor::Player)&&(1..=2).contains(requested)
                        &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::LiquidMemories}
                            if state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(|owned|owned.is_none()||*owned==Some(crate::content::PotionId::LiquidMemories))),
                        "Liquid Memories request retains its potion source and potency")?;
                }
                super::PotionEffect::LiquidMemoriesRetrieve{card}=>require(state.full_runtime&&effect.target==Some(Actor::Player)
                    &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::LiquidMemories}
                        if state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(Option::is_none))
                    &&state.piles.discard.iter().any(|owned|owned.handle()==*card),
                    "Liquid Memories retrieval retains one discard instance")?,
                super::PotionEffect::DistilledChaosTopCard{target,energy_on_use}=>require(state.full_runtime&&effect.target.is_none()
                    // Target and burst energy are captured together when the potion is used.
                    &&if target.is_none(){*energy_on_use==-1}else{(0..=999).contains(energy_on_use)}
                    &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::DistilledChaos} if distilled_chaos_use_slot(state,*slot))
                    &&target.as_ref().is_none_or(|owner|state.enemies.iter().any(|enemy|enemy.instance_id==*owner)),
                    "Distilled Chaos top action retains its captured target proposal")?,
                super::PotionEffect::DistilledChaosQueuedChild{child,target,energy_on_use,cancelled:_}=>require(
                    state.full_runtime&&effect.target.is_none()&&(0..=999).contains(energy_on_use)
                    &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::DistilledChaos} if distilled_chaos_use_slot(state,*slot))
                    &&state.queued_autoplay.contains_key(child)
                    &&target.as_ref().is_none_or(|owner|state.enemies.iter().any(|enemy|enemy.instance_id==*owner)),
                    "Distilled Chaos materialized child retains typed potion custody")?,
                super::PotionEffect::DuplicationRepeat{child,target,energy_on_use,cancelled:_}=>{
                    let parent=match &effect.source{Source::Card(parent)=>parent,_=>return Err(InputError::Invariant("Duplication repeat lost its source card".into()))};
                    let parent_owned=queued_repeat_parent_owned(state,parent,child);
                    require(state.full_runtime&&effect.target.is_none()&&*energy_on_use>=-1&&parent_owned
                        &&state.queued_autoplay.contains_key(child)
                        &&target.as_ref().is_none_or(|actor|match actor{Actor::Player=>true,Actor::Enemy(owner)=>state.enemies.iter().any(|enemy|enemy.instance_id==*owner)}),
                        "Duplication repeat retains its actual card and captured child")?;
                }
            }
        }
        EffectKind::ObtainPotion{..}=>require(state.full_runtime&&effect.target.is_none()
            &&state.item_context.as_ref().is_some_and(|items|
                match &effect.source {
                    Source::Potion{slot,id:crate::content::PotionId::EntropicBrew}=>*slot<items.potions().len()
                        &&(items.m15_profile()
                        ||(items.m20_profile()&&state.silent.source_character==Some(crate::content::Character::Defect))
                        ||items.complete_items()),
                    // Alchemize queues its obtain while the producing card is active.
                    Source::Card(owner)=>(items.m15_profile()||items.complete_cards())
                        &&state.in_play.as_ref().is_some_and(|card|card.handle()==*owner),
                    _=>false,
                }),
            "generated potion obtain retains its accepted Brew source")?,
        EffectKind::SilentItem(super::SilentItemEffect::SpecimenPoisonTransfer { callback_owner, amount }) => {
            require(state.full_runtime && *amount > 0
                && effect.source == Source::Actor(Actor::Player) && effect.target.is_none()
                && state.item_context.as_ref().is_some_and(|items|
                    (items.m15_profile()||items.complete_items()) && items.owns_relic(crate::content::RelicId::TheSpecimen))
                && state.enemies.iter().any(|enemy| &enemy.instance_id == callback_owner),
                "Specimen transfer requires its owned M15 callback actor and positive captured Poison")?;
        }
        EffectKind::Character(super::characters::CharacterEffect::Focus(delta)) => require(state.full_runtime
            &&((effect.target==Some(Actor::Player)&&super::cards::defect::valid_focus_application(state,&effect.source,*delta))||(*delta==-1&&state.character.orb_slots.iter().any(Option::is_some)
            &&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Player))
                if state.enemies.iter().any(|enemy|&enemy.instance_id==source
                    &&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireShield)
                    &&enemy.intent_id.as_str()=="shield_bash")))),
            "Focus adjustment requires its actual producer")?,
        EffectKind::ShieldBashFocus => require(state.full_runtime&&matches!((&effect.source,&effect.target),
            (Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|enemy|&enemy.instance_id==source
                &&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireShield)&&enemy.intent_id.as_str()=="shield_bash"
                &&enemy.life==ActorLife::Active&&enemy.hp>0)),"Shield Bash Focus continuation owner/intent")?,
        EffectKind::Character(action) => super::cards::defect::validate_character(state,effect,*action)?,
        EffectKind::GuardianChange(_) => {
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Guardian))),"Guardian change source/target")?;
        },
        EffectKind::CorruptHeartBuff=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|enemy|enemy.instance_id==*target&&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::CorruptHeart)&&enemy.hp>0&&enemy.life==ActorLife::Active&&enemy.intent_id.as_str()=="heart_buff")),"Heart buff must be selected, owner-local living work")?,
        // A pending selection keeps its own owner: a card parent must be the in-play card (checked
        // with the selection below); a power parent such as Melange's shuffle Scry may interrupt the play.
        EffectKind::Hook(Hook::CardAfterUse|Hook::CardAfterPlayed)=>require(state.full_runtime&&matches!(state.phase,Phase::PlayerAction|Phase::Selection)&&effect.target.is_none()
            &&matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card)) if owner==&card.handle())
            &&state.pending.iter().any(|pending|pending.source==effect.source&&pending.kind==EffectKind::FinishCard),
            "CardAfterUse requires the actual in-play card and its queued finish")?,
        // The callback is produced only by the shared discard owner, tagged with its origin.
        EffectKind::Hook(Hook::CardManuallyDiscarded)=>return Err(InputError::Invariant("manual-discard callback requires its tagged discard origin".into())),
        EffectKind::ManualDiscardCallback{origin}=>{
            // Only the shared discard owner creates this effect, tagged with its producer: a confirmed
            // selection's selected card, or a card or power discarding directly from the hand. Either is
            // valid in whatever continuation produced it; no phase is assumed (spire-oto.20, review m2).
            let (super::model::ManualDiscardOrigin::SelectionCommit|super::model::ManualDiscardOrigin::Direct)=origin;
            let moved=matches!(&effect.source,Source::Card(owner) if state.piles.discard.iter().any(|card|card.handle()==*owner));
            require(state.full_runtime&&effect.target.is_none()&&moved,
                "manual-discard relic callback requires the actually moved discarded card")?;
        },
        EffectKind::HexaghostBurn(_) => {
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Hexaghost))),"Hexaghost gate source/target")?;
        },
        EffectKind::GroundByrd=>{
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Byrd))),"Byrd ground source/target")?;
        },
        EffectKind::CardContinuation(continuation) => {
            let owner_matches = matches!((&effect.source, &state.in_play),
                (Source::Card(owner), Some(card)) if owner == &card.handle());
            let expected_card = match continuation {
                super::cards::DefectContinuation::GoForTheEyesWeak { .. } => crate::content::CardId::GoForTheEyes,
                super::cards::DefectContinuation::BarrageStart { .. }
                | super::cards::DefectContinuation::BarrageNext { .. } => crate::content::CardId::Barrage,
                super::cards::DefectContinuation::CompileDriverDraw => crate::content::CardId::CompileDriver,
            };
            let card_matches = state.in_play.as_ref().and_then(|card| card.full())
                .is_some_and(|card| card.id == expected_card);
            require(state.full_runtime && owner_matches && card_matches,
                "card continuation requires matching in-play card/source")?;
            match continuation {
                super::cards::DefectContinuation::GoForTheEyesWeak { amount } => {
                    let expected = state.in_play.as_ref().and_then(|card| card.full())
                        .map(|card| if card.upgrades > 0 { 2 } else { 1 });
                    require(expected == Some(*amount)
                        && matches!(effect.target.as_ref(), Some(Actor::Enemy(id))
                            if state.enemies.iter().any(|enemy| &enemy.instance_id == id)),
                        "Go for the Eyes continuation amount/target")?;
                }
                super::cards::DefectContinuation::BarrageStart { damage } => {
                    require(effect.target.as_ref().is_some_and(|target| captured_normal_damage_valid(state, target, *damage))
                        && matches!(effect.target.as_ref(), Some(Actor::Enemy(id))
                            if state.enemies.iter().any(|enemy| &enemy.instance_id == id)),
                        "Barrage start damage/target")?;
                }
                super::cards::DefectContinuation::BarrageNext { damage, remaining } => {
                    require(effect.target.as_ref().is_some_and(|target| captured_normal_damage_valid(state, target, *damage)) && (1..=9).contains(remaining)
                        && matches!(effect.target.as_ref(), Some(Actor::Enemy(id))
                            if state.enemies.iter().any(|enemy| &enemy.instance_id == id)),
                        "Barrage continuation damage/count/target")?;
                }
                super::cards::DefectContinuation::CompileDriverDraw =>
                    require(effect.target.is_none(), "Compile Driver continuation target")?,
            }
        }
        EffectKind::Damage(DamagePayload::EnemyMove(id)) => {
            let owner = match &effect.source { Source::Actor(Actor::Enemy(id)) => id, _ => return Err(InputError::Unsupported("enemy move without enemy source".into())) };
            let enemy = state.enemies.iter().find(|e| &e.instance_id == owner)
                .ok_or_else(|| InputError::Invariant("enemy move owner missing".into()))?;
            if !enemy.damage_entries.contains_key(id) {
                return Err(InputError::Unsupported("incompatible enemy damage move".into()));
            }
            require(effect.target == Some(Actor::Player), "enemy damage source/target")?;
        }
        EffectKind::ReplaceEnemy { parent, children } => {
            require(state.full_runtime && !children.is_empty(), "native replacement mode/children")?;
            let owner = match &effect.source {
                Source::Actor(Actor::Enemy(source)) if source == parent => source,
                _ => return Err(InputError::Unsupported("replacement source must be its parent actor".into())),
            };
            let actor = state.enemies.iter().find(|enemy| &enemy.instance_id == owner)
                .ok_or_else(|| InputError::Invariant("replacement parent missing".into()))?;
            require(effect.target.is_none(), "replacement has no target")?;
            require(actor.life == super::ActorLife::Active && actor.hp > 0,
                "replacement parent must be active")?;
            let split_latched = matches!((&actor.enemy_id, &actor.intent_id, &actor.full_memory),
                (ActorEnemyId::Full(crate::content::EnemyId::AcidSlimeL),
                    ActorIntentId::Full(super::FullIntentId::AcidSplit),
                    Some(super::enemies::EnemyMemory::AcidSlime { split_triggered: true }))
                | (ActorEnemyId::Full(crate::content::EnemyId::SpikeSlimeL),
                    ActorIntentId::Full(super::FullIntentId::SpikeSplit),
                    Some(super::enemies::EnemyMemory::SpikeSlime { split_triggered: true }))
                | (ActorEnemyId::Full(crate::content::EnemyId::SlimeBoss),
                    ActorIntentId::Full(super::FullIntentId::SlimeBossSplit),
                    Some(super::enemies::EnemyMemory::SlimeBoss { split_triggered: true })));
            require(split_latched, "replacement requires a selected Split latch")?;
            let expected = match (&actor.enemy_id, &actor.intent_id) {
                (ActorEnemyId::Full(crate::content::EnemyId::AcidSlimeL), ActorIntentId::Full(super::FullIntentId::AcidSplit)) => vec![crate::content::EnemyId::AcidSlimeM; 2],
                (ActorEnemyId::Full(crate::content::EnemyId::SpikeSlimeL), ActorIntentId::Full(super::FullIntentId::SpikeSplit)) => vec![crate::content::EnemyId::SpikeSlimeM; 2],
                (ActorEnemyId::Full(crate::content::EnemyId::SlimeBoss), ActorIntentId::Full(super::FullIntentId::SlimeBossSplit)) => vec![
                    crate::content::EnemyId::SpikeSlimeL, crate::content::EnemyId::AcidSlimeL],
                _ => return Err(InputError::Unsupported("replacement owner is not a qualified splitting Slime".into())),
            };
            require(children.as_slice() == expected.as_slice(), "replacement child identity/owner")?;
            if let Some(progress) = &state.replacement_progress {
                require(progress.parent == *parent && progress.children == *children
                    && progress.inherited_hp > 0 && progress.next_child == progress.prepared.len()
                    && progress.next_child <= progress.children.len(),
                    "replacement continuation matches current request")?;
            }
        }
        EffectKind::CollectorSuicide|EffectKind::AutomatonSuicide=>{
            let species=if effect.kind==EffectKind::CollectorSuicide{crate::content::EnemyId::Collector}else{crate::content::EnemyId::BronzeAutomaton};
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source!=target&&state.enemies.iter().any(|e|e.instance_id==*source&&e.enemy_id==ActorEnemyId::Full(species)&&e.hp==0)),"qualified boss death suicide source/target")?;
        },
        EffectKind::ReptomancerSuicide=>{
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source!=target&&state.enemies.iter().any(|e|&e.instance_id==source&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Reptomancer)&&e.hp==0)&&state.enemies.iter().any(|e|&e.instance_id==target)),"Reptomancer source cleanup owner")?;
        },
        EffectKind::ShapeSuicide|EffectKind::ShapeDamageComplete=>{
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&match e.enemy_id{ActorEnemyId::Full(crate::content::EnemyId::Exploder)=>e.intent_id.as_str()=="exploder_explode",ActorEnemyId::Full(crate::content::EnemyId::Spiker)=>effect.kind==EffectKind::ShapeDamageComplete,_=>false})),"qualified shape damage/death continuation")?;
        },
        EffectKind::PoisonTickComplete=>require(state.full_runtime&&matches!((&effect.source,&effect.target),
            (Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target
                &&state.enemies.iter().any(|enemy|&enemy.instance_id==target
                    &&matches!(enemy.life,ActorLife::Active|ActorLife::HalfDead))),
            "Poison tick completion retains its source owner")?,
        EffectKind::Catalyst=>require(state.full_runtime&&state.phase==Phase::PlayerAction
            &&matches!((&effect.source,&effect.target,&state.in_play,&state.play_context),
                (Source::Card(source),Some(Actor::Enemy(target)),Some(OwnedCard::Full(card)),Some(context))
                    if source==&super::card_state::handle(card.instance)&&card.id==crate::content::CardId::Catalyst
                        &&context.card==*source&&context.target.as_ref()==effect.target.as_ref()
                        &&state.enemies.iter().any(|enemy|&enemy.instance_id==target)),
            "Catalyst action retains its active card/target owner")?,
        EffectKind::RevivalHeal(n)=>{
            let Some(Actor::Enemy(owner))=&effect.target else{return Err(InputError::Invariant("revival heal target absent".into()))};let e=state.enemies.iter().find(|e|&e.instance_id==owner).unwrap();
            let dark=e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Darkling)&&e.life==ActorLife::HalfDead&&*n==e.max_hp/2&&e.hp==0&&e.intent_id.as_str()=="darkling_reincarnate";
            let rebirth=super::enemies::ascension::awakened_rebirth_max_hp(state.ascension);
            let awake=e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::AwakenedOne)&&e.life==ActorLife::Active&&e.hp==0&&*n==rebirth&&e.max_hp==rebirth&&e.intent_id.as_str()=="awa_rebirth"&&matches!(e.full_memory,Some(super::EnemyMemory::AwakenedOne{phase:super::enemies::AwakenedPhase::Rebirth,..}));
            require(state.full_runtime&&effect.source==Source::Actor(Actor::Enemy(owner.clone()))&&(dark||awake),"qualified revival heal stage/owner")?;
        },
        EffectKind::DarklingCollapse|EffectKind::DarklingRevive|EffectKind::DarklingsDefeat=>{
            let Some(Actor::Enemy(owner))=&effect.target else{return Err(InputError::Invariant("Darkling lifecycle target absent".into()))};
            let e=state.enemies.iter().find(|e|&e.instance_id==owner).unwrap();
            require(state.full_runtime&&effect.source==Source::Actor(Actor::Enemy(owner.clone()))&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Darkling)&&e.life==ActorLife::HalfDead,"qualified Darkling lifecycle owner")?;
            require(match effect.kind{EffectKind::RevivalHeal(n)=>n==e.max_hp/2&&e.hp==0&&e.intent_id.as_str()=="darkling_reincarnate",EffectKind::DarklingRevive=>e.hp==e.max_hp/2,EffectKind::DarklingCollapse=>e.hp==0,EffectKind::DarklingsDefeat=>state.enemies.iter().filter(|e|e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Darkling)).all(|e|e.hp==0&&e.life==ActorLife::HalfDead),_=>false},"Darkling lifecycle stage")?;
        },
        EffectKind::AwakenedCollapse|EffectKind::AwakenedRebirth|EffectKind::AwakenedCanLose=>{
            let Some(Actor::Enemy(owner))=&effect.target else{return Err(InputError::Invariant("Awakened lifecycle target absent".into()))};let e=state.enemies.iter().find(|e|&e.instance_id==owner).unwrap();
            let stage=matches!(effect.kind,EffectKind::AwakenedCollapse|EffectKind::AwakenedRebirth)&&e.life==ActorLife::HalfDead&&e.hp==0||effect.kind==EffectKind::AwakenedCanLose&&e.life==ActorLife::Active&&e.hp==super::enemies::ascension::awakened_rebirth_max_hp(state.ascension);
            require(state.full_runtime&&effect.source==Source::Actor(Actor::Enemy(owner.clone()))&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::AwakenedOne)&&matches!(e.full_memory,Some(super::EnemyMemory::AwakenedOne{phase:super::enemies::AwakenedPhase::Rebirth,..}))&&stage,"qualified Awakened lifecycle stage/owner")?;
        },
        EffectKind::TransientFade|EffectKind::MawNom{..}=>{
            let Some(Actor::Enemy(owner))=&effect.target else{return Err(InputError::Invariant("Act3 ordinary continuation owner absent".into()))};let e=state.enemies.iter().find(|e|&e.instance_id==owner).unwrap();
            require(state.full_runtime&&effect.source==Source::Actor(Actor::Enemy(owner.clone()))&&e.life==ActorLife::Active&&e.hp>0,"ordinary continuation live owner")?;
            require(match (&effect.kind,&e.full_memory){(EffectKind::TransientFade,Some(super::EnemyMemory::Transient{turns,..}))=>i32::from(*turns)==super::enemies::ascension::transient_fading(state.ascension)&&e.full_powers.iter().any(|p|p.id.0=="fading"&&p.state.amount==1),(EffectKind::MawNom{remaining},Some(super::EnemyMemory::Maw{turns,..}))=>*remaining>0&&*remaining<=(*turns+1)/2,_=>false},"ordinary continuation qualified stage/count")?;
        },
        EffectKind::ObtainParasite=>{
            require(state.full_runtime&&effect.target==Some(Actor::Player)&&state.player.hp>0&&matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.enemies.iter().any(|e|&e.instance_id==owner&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::WrithingMass)&&e.hp>0&&matches!(e.full_memory,Some(super::EnemyMemory::WrithingMass{parasite_used:true,parasite_pending:true,..})))),"accepted Parasite execution owner")?;
        },
        EffectKind::ShelledArmorBreak=>{
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|enemy|&enemy.instance_id==source&&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::ShelledParasite))),"Plated Armor removal owner")?;
        },
        EffectKind::ResetMalleable=>{
            require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(a)),Some(Actor::Enemy(b))) if a==b&&state.enemies.iter().any(|e|&e.instance_id==a&&matches!(e.enemy_id,ActorEnemyId::Full(crate::content::EnemyId::WrithingMass|crate::content::EnemyId::SnakePlant))&&e.hp>0)),"Malleable source reset owner")?;
        },
        EffectKind::CaptureStasis{orb}=>require(state.full_runtime&&!state.stasis.contains_key(orb)&&effect.source==Source::Actor(Actor::Enemy(orb.clone()))&&effect.target==Some(Actor::Enemy(orb.clone()))&&state.enemies.iter().any(|e|e.instance_id==*orb&&e.hp>0&&e.life==ActorLife::Active&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::BronzeOrb)&&e.intent_id.as_str()=="orb_stasis"),"Stasis capture producer/custody")?,
        EffectKind::ReleaseStasis{orb}=>require(state.full_runtime&&state.stasis.contains_key(orb)&&effect.source==Source::Actor(Actor::Enemy(orb.clone()))&&effect.target==Some(Actor::Enemy(orb.clone()))&&state.enemies.iter().any(|e|e.instance_id==*orb&&e.hp==0&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::BronzeOrb)),"Stasis return death/custody")?,
        EffectKind::TimeWarpEndTurn=>require(state.full_runtime&&effect.target.is_none()&&matches!(&effect.source,Source::Actor(Actor::Enemy(owner)) if state.pending_time_warp.as_ref()==Some(owner)&&state.enemies.iter().any(|e|e.instance_id==*owner&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::TimeEater)&&e.life==ActorLife::Active&&e.hp>0&&e.full_powers.iter().any(|p|p.id.0=="time_warp"&&p.state.amount==0))),"Time Warp barrier owner/request")?,
        EffectKind::TimeEaterCleanse=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::TimeEater)&&e.life==ActorLife::Active&&e.hp>0&&e.intent_id.as_str()=="time_haste"&&matches!(e.full_memory,Some(super::EnemyMemory::TimeEater{haste_used:true})))),"Haste cleanse selected owner")?,
        EffectKind::ChampCleanse=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Champ)&&e.life==ActorLife::Active&&e.hp>0)),"Champ cleanse source/target")?,
        EffectKind::BookStab{remaining}=>require(state.full_runtime&&(1..=i32::MAX as u32).contains(remaining)&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::BookOfStabbing)&&e.life==ActorLife::Active&&e.hp>0)),"Book stab producer/count")?,
        EffectKind::SpawnEnemy(request)=>{
            require(effect.source==Source::Actor(Actor::Enemy(request.summoner.clone()))&&effect.target.is_none()&&state.spawn_progress.is_none(),"summon request custody/source")?;
            super::enemies::act2::spawn::validate_request(state,request)?;
        },
        EffectKind::CompleteSpawn=>{
            let progress=state.spawn_progress.as_ref().ok_or_else(||InputError::Invariant("summon continuation custody absent".into()))?;
            require(effect.source==Source::Actor(Actor::Enemy(progress.request.summoner.clone()))&&effect.target==Some(Actor::Enemy(progress.request.summoner.clone())),"summon continuation source/target")?;
            super::enemies::act2::spawn::validate_request(state,&progress.request)?;
        },
        EffectKind::RallyGremlins{remaining}=>require(state.full_runtime&&(1..=2).contains(remaining)&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::GremlinLeader)&&e.life==super::ActorLife::Active&&e.hp>0)),"Rally producer/count")?,
        EffectKind::ProtectGremlin=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::GremlinShield)&&e.life==super::ActorLife::Active&&e.hp>0)),"Shield Protect producer")?,
        EffectKind::SetEnemyMove{intent}=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source==target&&state.enemies.iter().any(|e|e.instance_id==*target&&match (&e.enemy_id,intent.as_str()){
            (ActorEnemyId::Full(crate::content::EnemyId::GremlinMad),"gremlin_scratch")|(ActorEnemyId::Full(crate::content::EnemyId::GremlinSneaky),"gremlin_puncture")|(ActorEnemyId::Full(crate::content::EnemyId::GremlinShield),"gremlin_protect"|"gremlin_bash")|(ActorEnemyId::Full(crate::content::EnemyId::GremlinWizard),"gremlin_charge"|"gremlin_blast")|(ActorEnemyId::Full(crate::content::EnemyId::TorchHead),"torch_attack")
            |(ActorEnemyId::Full(crate::content::EnemyId::AcidSlimeL),"acid_split")|(ActorEnemyId::Full(crate::content::EnemyId::SpikeSlimeL),"spike_split")=>true,_=>false})),"deterministic actor SetMove producer/intent")?,
        EffectKind::EscapeEnemy=>require(state.full_runtime&&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Enemy(target))) if source!=target&&state.enemies.iter().any(|e|e.instance_id==*source&&e.hp==0&&(e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::GremlinLeader)||e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::AwakenedOne)&&matches!(e.full_memory,Some(super::EnemyMemory::AwakenedOne{phase:super::enemies::AwakenedPhase::Second,..}))&&state.enemies.iter().any(|e|e.instance_id==*target&&e.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::Cultist))))),"qualified final-death escape source/target")?,
        EffectKind::Damage(DamagePayload::FullEnemyMove(id)) => {
            let owner = match &effect.source { Source::Actor(Actor::Enemy(id)) => id,
                _ => return Err(InputError::Unsupported("full enemy move without typed enemy source".into())) };
            let enemy = state.enemies.iter().find(|e| &e.instance_id == owner)
                .ok_or_else(|| InputError::Invariant("full enemy move owner missing".into()))?;
            if enemy.life != super::ActorLife::Active || enemy.hp <= 0
                || !matches!(&enemy.enemy_id, ActorEnemyId::Full(_))
                || !enemy.full_damage_entries.contains_key(id) {
                return Err(InputError::Unsupported("unhandled full enemy damage intent".into()));
            }
            require(effect.target == Some(Actor::Player), "full enemy damage source/target")?;
        }
        EffectKind::GainBlock(n) => require(*n >= 0 && (state.full_runtime || *n <= 1007), "block payload bounds")?,
        EffectKind::Heal(n) => {
            require(*n >= 0 && (effect.target == Some(Actor::Player)
                || (state.full_runtime && matches!(effect.target, Some(Actor::Enemy(_))))), "healing bounds/target")?;
            if state.full_runtime && *n > 999 {
                return Err(InputError::bound("heal_amount", 999, i128::from(*n)));
            }
            require(*n <= 999, "healing bounds/target")?;
        }
        EffectKind::NeowsLament=>require(state.full_runtime&&effect.source==Source::None&&effect.target==Some(Actor::Player),"Lament mode/source/target")?,
        EffectKind::IncreaseMaxHpThenHeal(n) => require(state.full_runtime && (1..=10).contains(n)
            && effect.source == Source::Actor(Actor::Player)
            && effect.target == Some(Actor::Player),
            "native max-HP increase/queued heal mode/source/target/bounds")?,
        EffectKind::Silent(work)=>super::cards::validate_silent_work(state,effect,work)?,
        EffectKind::Defect(work)=>super::cards::defect::validate_work(state,effect,work)?,
        EffectKind::Colorless(work)=>super::cards::validate_colorless_work(state,effect,work)?,
        EffectKind::ShuffleDraw=>require(state.full_runtime&&effect.target.is_none()
            &&matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card)) if owner==&card.handle()),
            "native combined draw shuffle requires its live card source")?,
        EffectKind::Draw(n) => require(if state.full_runtime&&state.silent.history_enabled{*n>=0}else{(0..=10).contains(n)}, "draw payload bounds")?,
        EffectKind::DrawOne=>require(state.full_runtime&&state.piles.hand.len()<10&&!state.piles.draw.is_empty(),"native draw-one membership/cap")?,
        EffectKind::AfterCardDrawn{card}=>require(state.full_runtime&&effect.target==Some(Actor::Player)&&state.piles.hand.iter().any(|c|c.handle()==*card),"native on-draw identity/target")?,
        EffectKind::GainEnergy(n) => {
            if let Source::Card(owner) = &effect.source {
                let energy_card = super::piles::owned_full_cards(state).find(|card| {
                    super::card_state::handle(card.instance) == *owner
                        && matches!(card.id, crate::content::CardId::Turbo | crate::content::CardId::Sunder)
                });
                if let Some(card) = energy_card {
                    let amount = if card.id == crate::content::CardId::Sunder || card.upgrades > 0 { 3 } else { 2 };
                    require(*n == amount && state.in_play.as_ref().is_some_and(|card| card.handle() == *owner),
                        "Turbo or Sunder energy requires its current in-play owner")?;
                }
            }
            let capped=super::cards::defect::capped_energy_source(state,&effect.source,*n)||super::cards::watcher::capped_energy_source(state,&effect.source,*n);
            if matches!(effect.source, Source::Potion { .. }) {
                require(capped, "energy potion retains its exact slot, amount and current owner")?;
            }
            // BerserkPower grants its whole stacked amount at each start of turn; stacks add without a cap and never
            // shrink, so the queued gain is at most the live amount (spire-3xq F2-A).
            let berserk=effect.source==Source::Actor(Actor::Player)
                &&state.player_full_powers.iter().any(|p|p.id.0=="berserk"&&(1..=p.state.amount).contains(n));
            require(state.full_runtime && (if capped{*n>=0}else{(1..=4).contains(n)||berserk})
                && effect.target == Some(Actor::Player), "native energy payload bounds/target")?;
        }
        // LoseEnergyAction keeps no card reference: a queued Void loss resolves
        // after a later action moves the drawn Void anywhere it remains owned.
        // Energy Down's queued start-of-turn loss is player-owned and matches the persisting power.
        EffectKind::LoseEnergy(n)=>require(state.full_runtime&&effect.target==Some(Actor::Player)&&(*n==1&&matches!(&effect.source,Source::Card(id) if super::piles::owned_full_cards(state).any(|c|super::card_state::handle(c.instance)==*id&&c.id==crate::content::CardId::Void))
            ||effect.source==Source::Actor(Actor::Player)&&state.player_full_powers.iter().any(|p|p.id.0=="energy_down"&&p.state.amount==*n)),"Void actual-draw energy owner/amount")?,
        EffectKind::CreateCard { id, destination: _, upgrades } => {
            let supported = matches!((*id, *upgrades),
                (crate::content::CardId::Miracle, 0 | 1)
                    | (crate::content::CardId::BloodForBlood, 0 | 1)
                    | (crate::content::CardId::Slimed, 0)
                    | (crate::content::CardId::Dazed, 0)
                    | (crate::content::CardId::Wound, 0)
                    | (crate::content::CardId::Void, 0)
                    | (crate::content::CardId::Burn, 0 | 1)
                    | (crate::content::CardId::EndlessAgony, 0 | 1)
                    | (crate::content::CardId::Shiv, 0 | 1))
                || (*id,*upgrades)==(crate::content::CardId::Necronomicurse,0)
                    &&super::cards::curses::sourced_from(state,&effect.source,crate::content::CardId::Necronomicurse);
            require(state.full_runtime && supported && effect.target == Some(Actor::Player),
                "native generated-card support/target")?;
        }
        EffectKind::ExhaustHandCard { instance } => {
            require(state.full_runtime && effect.target.is_none()
                && state.piles.hand.iter().any(|card| card.full().is_some_and(|c| c.instance == *instance)),
                "forced exhaustion hand owner/mode")?;
            require(matches!((&effect.source, &state.in_play), (Source::Card(owner), Some(card)) if *owner == card.handle()),
                "forced exhaustion in-play parent")?;
        }
        EffectKind::ExhaustBatchStart { finish, .. } => {
            require(state.full_runtime && effect.target.is_none()
                && matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card)) if owner==&card.handle()),
                "exhaust batch start requires current in-play card")?;
            validate_exhaust_batch_finish(finish,state)?;
        }
        EffectKind::ExhaustBatchContinue(batch) => {
            require(state.full_runtime && effect.target.is_none()
                && matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card)) if owner==&batch.owner&&owner==&card.handle()),
                "exhaust batch continuation requires current parent")?;
            require(batch.candidates.len()<=10 && batch.committed<=10 && batch.remaining<=10
                && batch.candidates.len()+batch.committed as usize<=10
                && (!batch.random || u32::from(batch.remaining)+batch.committed<=10)
                && if batch.random { batch.candidates.is_empty() && usize::from(batch.remaining)<=state.piles.hand.len() }
                    else { batch.candidates.iter().all(|candidate|state.piles.hand.iter().any(|owned|owned.handle()==*candidate)) }
                && (batch.random || usize::from(batch.remaining)==batch.candidates.len()),
                "exhaust batch finite progress bounds")?;
            let mut unique=BTreeSet::new();
            for candidate in &batch.candidates {
                require(unique.insert(candidate) && state.card_ids_issued.contains(candidate),
                    "exhaust batch candidate identities")?;
            }
            validate_exhaust_batch_finish(&batch.finish,state)?;
        }
        EffectKind::CopyCard { source, destination } => {
            require(state.full_runtime
                && *destination == super::command::CardDestination::Discard
                && effect.target.is_none(),
                "native copy mode/destination")?;
            require(matches!((&effect.source, &state.in_play),
                (Source::Card(owner), Some(card)) if owner == source && owner == &card.handle()),
                "copy source must be the current in-play card")?;
        }
        EffectKind::ApplyPower { id, amount } | EffectKind::ReducePower { id, amount } => {
            let signed_apply = state.full_runtime && *id == PowerId::Strength
                && matches!(effect.kind, EffectKind::ApplyPower { .. });
            require(if signed_apply { *amount != 0 && *amount >= -1002 } else { *amount > 0 }, "power payload bounds")?;
            if *id == PowerId::Strength { require(*amount <= 1002, "Strength payload bounds")?; }
            if *id == PowerId::Ritual {
                let cultist_target = match &effect.target {
                    Some(Actor::Enemy(id)) => state.enemies.iter().any(|e| &e.instance_id == id && e.enemy_id == EnemyKind::Cultist),
                    _ => false,
                };
                require(*amount == 3 && cultist_target, "Ritual payload")?;
            }
        }
        EffectKind::ApplyFullPower{id,amount} if matches!(id.0,"buffer"|"repair"|"draw"|"hello_world"|"creative_ai"|"equilibrium"|"rebound"|"energized_blue"|"bias"|"loop"|"electrodynamics"|"lock_on"|"static_discharge"|"storm"|"heatsinks"|"amplify"|"echo_form")=>super::cards::defect::validate_power_application(state,effect,*id,*amount)?,
        EffectKind::ApplyFullPower { id, amount } if matches!(id.0,"mayhem"|"panache"|"sadistic_nature") =>
            super::cards::validate_colorless_power_application(state,effect,*id,*amount)?,
        EffectKind::ApplyFullPower { id, amount } if id.0=="duplication" => require(state.full_runtime
            &&(1..=2).contains(amount)&&effect.target==Some(Actor::Player)
            &&matches!(&effect.source,Source::Potion{slot,id:crate::content::PotionId::DuplicationPotion}
                if state.item_context.as_ref().and_then(|items|items.potions().get(*slot))
                    .is_some_and(|owned|owned.is_none()||*owned==Some(crate::content::PotionId::DuplicationPotion))),
            "Duplication charges require their actual potion and bounded potency")?,
        EffectKind::ApplyFullPower { id, amount } if id.0=="combust" => {require(state.full_runtime
            && *amount==if state.in_play.as_ref().and_then(OwnedCard::full).is_some_and(|card|card.upgrades>0){7}else{5}
            && matches!((&effect.source,&effect.target,&state.in_play),(Source::Card(owner),Some(Actor::Player),Some(card))
                if owner==&card.handle()&&card.full().is_some_and(|live|live.id==crate::content::CardId::Combust)),
            "Combust application requires its current player card owner and exact payload")?;},
        EffectKind::ApplyFullPower { id, amount } if id.0=="pen_nib"=>require(state.full_runtime
            &&effect.target==Some(Actor::Player)&&*amount==1
            &&effect.source==Source::Relic(crate::content::RelicId::PenNib)
            &&state.item_context.as_ref().is_some_and(|items|items.complete_items()&&items.owns_relic(crate::content::RelicId::PenNib)),
            "Pen Nib power requires its owned complete relic and exact player payload")?,
        EffectKind::ApplyFullPower { id, amount } if matches!(id.0,"mark"|"block_return")=>{
            let expected=if id.0=="mark"{crate::content::CardId::PressurePoints}else{crate::content::CardId::TalkToTheHand};
            let owner=match &effect.source{Source::Card(owner)=>Some(owner),_=>None};
            let current=owner.and_then(|owner|state.in_play.as_ref().filter(|card|card.handle()==*owner)
                .or_else(||state.piles.hand.iter().find(|card|card.handle()==*owner)));
            require(state.full_runtime&&state.item_context.as_ref().is_some_and(|items|items.m25_cards())
                // Like every ApplyPowerAction, a target its own hit killed is a shared no-op
                // (powers::apply_effect_inner), so only enemy identity is required here.
                &&matches!((&effect.target,current), (Some(Actor::Enemy(target)),Some(card))
                    if state.enemies.iter().any(|enemy|enemy.instance_id==*target)
                        &&card.full().is_some_and(|live|live.id==expected&&live.local.magic_number==Some(*amount)))
                &&*amount>0,"Watcher enemy debuff requires its exact live card/target/value")?;
        }
        EffectKind::ApplyFullPower { id, amount } if super::cards::watcher::cards_active(state)&&super::cards::watcher::power_id(*id)=>
            require(super::cards::watcher::valid_power_application(state,effect,*id,*amount),"Watcher power exact player/card/numeric owner")?,
        EffectKind::ApplyFullPower { id, amount } => require(state.full_runtime &&
            (if id.0=="mode_shift"{*amount>0}
                else if id.0=="focus"{(effect.target==Some(Actor::Player)&&super::cards::defect::valid_focus_application(state,&effect.source,*amount))||(*amount==-1&&state.character.orb_slots.iter().any(Option::is_some)
                    &&matches!((&effect.source,&effect.target),(Source::Actor(Actor::Enemy(source)),Some(Actor::Player))
                        if state.enemies.iter().any(|enemy|&enemy.instance_id==source&&enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireShield)&&enemy.intent_id.as_str()=="shield_bash")))}
                else if id.0=="wraith_form"{*amount<0}
                else if id.0=="strength" { (-1002..=1002).contains(amount) }
                else if id.0=="dexterity" { (-1002..=1002).contains(amount) && *amount != 0 }
                else if id.0=="poison" { *amount > 0 }
                else { (1..=1002).contains(amount) }), "full power payload bounds")?,
        EffectKind::ReduceFullPower { id: _, amount } =>
            require(state.full_runtime && (1..=1002).contains(amount), "full power reduction bounds")?,
        EffectKind::Ironclad(super::cards::IroncladEffect::LimitBreakDispatch) => require(
            state.full_runtime && effect.target==Some(Actor::Player)
                && matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card))
                    if owner==&card.handle()&&card.full().is_some_and(|live|live.id==crate::content::CardId::LimitBreak)),
            "Limit Break dispatch owner/mode/target")?,
        EffectKind::Ironclad(super::cards::IroncladEffect::InfernalBladeGenerate) => require(
            state.full_runtime && state.phase==Phase::PlayerAction && effect.target.is_none()
                && matches!((&effect.source,&state.in_play,&state.play_context),
                    (Source::Card(owner),Some(OwnedCard::Full(card)),Some(context))
                        if owner==&super::card_state::handle(card.instance)&&context.card==*owner
                            &&card.id==crate::content::CardId::InfernalBlade)
                && state.pending.iter().any(|pending|pending.source==effect.source
                    &&pending.kind==EffectKind::FinishCard),
            "Infernal Blade generation requires its owned in-flight card continuation")?,
        EffectKind::Ironclad(super::cards::IroncladEffect::DropkickDispatch{damage}) => require(
            state.full_runtime && effect.target.as_ref().is_some_and(|target| captured_normal_damage_valid(state, target, *damage))
                && matches!((&effect.source,&effect.target,&state.in_play),(Source::Card(owner),Some(Actor::Enemy(target)),Some(card))
                    if owner==&card.handle()&&card.full().is_some_and(|live|live.id==crate::content::CardId::Dropkick)
                        &&state.enemies.iter().any(|enemy|&enemy.instance_id==target&&enemy.life==super::ActorLife::Active&&enemy.hp>0)),
            "Dropkick dispatch owner/mode/target/damage")?,
        EffectKind::Ironclad(super::cards::IroncladEffect::RampageGrow{family,amount}) => require(
            state.full_runtime && effect.target.is_none() && matches!(*amount,5|8)
                && matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card))
                    if owner==&card.handle()&&card.full().is_some_and(|live|live.id==crate::content::CardId::Rampage&&live.copy_family==*family)),
            "Rampage post-hit family growth owner/mode/amount")?,
        EffectKind::Ironclad(super::cards::IroncladEffect::ReaperResolve{targets,next,healed}) => require(
            state.full_runtime&&effect.target.is_none()&&*next<=targets.len()&&*healed>=0
                &&targets.iter().all(|(target, damage)| captured_normal_damage_valid(state, &Actor::Enemy(target.clone()), *damage))
                &&matches!((&effect.source,&state.in_play),(Source::Card(owner),Some(card))
                    if owner==&card.handle()&&card.full().is_some_and(|live|live.id==crate::content::CardId::Reaper)),
            "Reaper ordered-hit progress owner/mode/bounds")?,
        EffectKind::FinishCard => require(match &effect.source {
            Source::Card(id) => state.in_play.as_ref().is_some_and(|card|id==&card.handle()),
            _ => false,
        }, "card continuation requires matching active owner")?,
        EffectKind::SelectCard { candidates, .. } | EffectKind::SelectCards { candidates, .. } => {
            require(match (&effect.source, &state.in_play) {
                (Source::Card(parent), Some(card)) => parent == &card.handle(),
                _ => false,
            }, "selection requires current in-play parent")?;
            let mut unique = BTreeSet::new();
            for candidate in candidates {
                require(unique.insert(candidate), "duplicate selection candidate")?;
                require(owned_cards(&state.piles, state.in_play.as_ref()).any(|card| &card.handle() == candidate),
                    "selection candidate ownership")?;
            }
        }
        EffectKind::SelectNightmareCard => require(state.full_runtime && effect.target.is_none()
            && state.phase==Phase::PlayerAction
            && matches!((&effect.source,&state.in_play),
                (Source::Card(parent),Some(owner)) if parent==&owner.handle()
                    &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Nightmare)),
            "Nightmare selection requires its current actual in-play card")?,
        EffectKind::NightmareCopy { owner, installation_id } => require(state.full_runtime
            && effect.source==Source::Actor(Actor::Player)&&effect.target==Some(Actor::Player)
            &&player_start_pass(state)
            &&state.nightmare_templates.iter().any(|pending|pending.owner==*owner
                &&pending.installation_id==*installation_id
                &&pending.delivery_turn==state.turn&&pending.delivered<3),
            "Nightmare copy requires its due player pre-draw template owner")?,
        EffectKind::SelectHandCardsAfterDraw { required, disposition, .. } => {
            require(match (&effect.source, &state.in_play) {
                (Source::Card(parent), Some(card)) => parent == &card.handle(),
                (Source::Potion { slot, id: crate::content::PotionId::Elixir }, None) => valid_potion_slot(state,*slot)
                    && *required == 0 && *disposition == SelectionDisposition::Exhaust
                    && effect.target.as_ref() == Some(&Actor::Player)
                    && state.item_context.as_ref().and_then(|items|items.potions().get(*slot))
                        .is_some_and(|potion|*potion==Some(crate::content::PotionId::Elixir)||potion.is_none()),
                _ => false,
            }, "captured selection requires current owned card or finite Elixir parent")?;
        }
        EffectKind::OpenRetainSelection{limit}=>require(state.full_runtime&&*limit>0
            &&effect.source==Source::Actor(Actor::Player)&&effect.target==Some(Actor::Player)
            &&state.phase==Phase::EnemyTurn&&state.pending_selection.is_none()
            &&state.pending.iter().filter(|pending|pending.kind==EffectKind::DiscardHand).count()==1
            &&state.hook_events.iter().any(|event|event.hook==Hook::PlayerPreEndTurnCards
                &&event.source==Source::Actor(Actor::Player)&&event.target==Some(Actor::Player))
            &&state.player_full_powers.iter().any(|power|power.id.0=="retain_cards"&&power.state.amount==*limit),
            "retain selection requires an owned live pre-discard EndTurn power callback")?,
        EffectKind::Terminal(outcome) => require(match outcome {
            Outcome::Escaped=>state.full_runtime&&state.silent.smoked&&state.player.hp>0,
            Outcome::Victory => super::enemies::act2::combat_victory_ready(state) && state.player.hp > 0,
            Outcome::Death => state.player.hp == 0 && (state.full_runtime || state.enemies.iter().any(|e|
                e.life == super::ActorLife::Active && e.hp > 0)),
        }, "terminal payload actors")?,
        _ => (),
    }
    Ok(())
}

fn validate_exhaust_batch_finish(finish:&super::model::ExhaustBatchFinish,state:&State)->Result<(),InputError>{
    match finish {
        super::model::ExhaustBatchFinish::BlockPerExhaust(amount)=>require((0..=1002).contains(amount),"exhaust batch Block bounds"),
        super::model::ExhaustBatchFinish::DamagePerExhaust{target,damage}
        |super::model::ExhaustBatchFinish::DamageAfterBatch{target,damage}=>{
            validate_actor(target,state)?;
            require(captured_normal_damage_valid(state, target, *damage),"exhaust batch damage bounds")
        }
    }
}

/// The player's start-of-turn pass, or a selection opened inside it: the pre-draw powers run in power-list order, so
/// an earlier power's selection (Foresight's Scry) suspends a later one's queued work, such as Nightmare's delivery
/// (lane D Q14, spire-d8g E9).
pub(in crate::combat) fn player_start_pass(state:&State)->bool{
    state.phase==Phase::PlayerStart||state.phase==Phase::Selection
        &&state.pending_selection.as_ref().is_some_and(|selection|selection.resume.phase==Phase::PlayerStart)
}

/// Copies retain their producer's identity and family while that card moves
/// through its ordinary zones. The queue keeps the captured copy in custody.
pub(in crate::combat) fn queued_repeat_parent_owned(state:&State,parent:&CardHandle,child:&CardHandle)->bool{
    parent != child && state.queued_autoplay.get(child).and_then(OwnedCard::full).is_some_and(|copy|
        super::piles::owned_full_cards(state).any(|card|super::card_state::handle(card.instance)==*parent
            &&card.id==copy.id&&card.copy_family==copy.copy_family))
}

fn validate_autoplay_runtime(state:&State)->Result<(),InputError>{
    let queued_refs=state.pending.iter().chain(state.current.iter()).filter_map(|effect|match &effect.kind{
        EffectKind::Ironclad(super::cards::IroncladEffect::HavocQueued{child,..}|super::cards::IroncladEffect::DoubleTapRepeat{child,..})=>Some(child),
        EffectKind::Defect(super::cards::DefectEffect::Repeat{child,..})
            |EffectKind::Silent(super::cards::SilentEffect::BurstRepeat{child,..})
            |EffectKind::Colorless(super::cards::ColorlessEffect::MayhemAutoplay{child,..})
            |EffectKind::Watcher(super::cards::watcher::WatcherEffect::OmnisciencePlay{child,..}|super::cards::watcher::WatcherEffect::OmniscienceRepeat{child,..})=>Some(child),
        EffectKind::Potion(super::PotionEffect::DistilledChaosQueuedChild{child,..}|super::PotionEffect::DuplicationRepeat{child,..})=>Some(child),_=>None
    }).collect::<Vec<_>>();
    let unique_queued=queued_refs.iter().map(|handle|(*handle).clone()).collect::<BTreeSet<_>>();
    // Terminal deliberately clears action continuations while retaining physical
    // queued children for exit/Run settlement. Their full census is checked below.
    let terminal=state.phase==Phase::Terminal&&state.outcome.is_some();
    require(unique_queued.len()==queued_refs.len()&&(terminal||unique_queued.len()==state.queued_autoplay.len())
        &&unique_queued.iter().all(|handle|state.queued_autoplay.contains_key(handle)
            &&state.card_ids_issued.contains(handle)) ,"queued autoplay card custody/reference")?;
    let ownership=match (&state.play_context,&state.in_play){
        (None,_)=>state.play_frames.is_empty(),
        (Some(context),Some(card))=>state.full_runtime&&context.card==card.handle()&&context.energy_on_use>=-1&&context.paid>=0,
        _=>false,
    };
    require(ownership,"autoplay active owner/context")?;
    require(state.play_frames.len()<=1,"only one card-queue dispatch can be active")?;
    if let Some(frame)=state.play_frames.last(){
        let source_owned=match &frame.parent_owner{
            super::model::PlayFrameParentOwner::Card(handle)=>handle!=&frame.child&&state.card_ids_issued.contains(handle)
                &&super::piles::owned_full_cards(state).any(|card|super::card_state::handle(card.instance)==*handle),
            super::model::PlayFrameParentOwner::Potion{slot,id}=>*id==crate::content::PotionId::DistilledChaos
                &&distilled_chaos_use_slot(state,*slot),
        };
        require(source_owned&&state.card_ids_issued.contains(&frame.child)
            &&state.play_context.as_ref().is_some_and(|context|context.card==frame.child
                &&context.disposition==frame.disposition&&context.target==frame.target
                &&context.energy_on_use==frame.captured_energy&&context.paid==frame.paid),
            "autoplay dispatch source/child linkage")?;
    }
    Ok(())
}

pub(super) fn validate_runtime(state: &State) -> Result<(), InputError> {
    require(state.silent.card_offer.is_none()||state.full_runtime&&state.phase==Phase::Selection
        &&state.pending_selection.is_none(),"generated offer has a unique native selection phase")?;
    super::enemies::act1::thieves::validate_state(state)?;
    super::cards::validate_colorless_state(state)?;
    super::cards::watcher::validate_deva_state(state)?;
    require(state.content_id == CONTENT_ID, "runtime content")?;
    require(state.full_runtime||state.silent==super::cards::SilentState::default(),"legacy mode cannot carry green continuation state")?;
    require(state.full_runtime||state.damage_events_this_combat==0,"legacy mode cannot carry native damage-event history")?;
    require((1..=i32::MAX as u32).contains(&state.turn), "turn bounds")?;
    require(state.resolved_effects <= 100000, "dispatch count bounds")?;
    validate_autoplay_runtime(state)?;
    if let Some(fault) = &state.fault {
        // Diagnostic state may retain an interrupted payload and inconsistent gameplay.
        return require(fault.resolved_effects == state.resolved_effects, "fault count");
    }
    require(state.resolved_effects < 100000, "unfaulted dispatch guard")?;
    let shield=state.enemies.iter().filter(|enemy|enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireShield)).collect::<Vec<_>>();
    let spear=state.enemies.iter().filter(|enemy|enemy.enemy_id==ActorEnemyId::Full(crate::content::EnemyId::SpireSpear)).collect::<Vec<_>>();
    let pair=state.full_runtime&&shield.len()==1&&spear.len()==1
        &&state.actor_slots.get(&shield[0].instance_id)==Some(&0)&&state.actor_slots.get(&spear[0].instance_id)==Some(&1);
    require(state.facing.is_none()||pair,"encounter facing belongs only to the canonical Shield-left/Spear-right pair")?;
    let surrounded=state.player_full_powers.iter().filter(|power|power.id.0=="surrounded").collect::<Vec<_>>();
    require(surrounded.is_empty()||pair&&surrounded.len()==1&&surrounded[0].state.amount==1,
        "Surrounded is a single Shield/Spear encounter marker")?;
    if pair {
        let both_alive=shield[0].hp>0&&shield[0].life==ActorLife::Active&&spear[0].hp>0&&spear[0].life==ActorLife::Active;
        require(!both_alive||surrounded.len()==1&&surrounded[0].state.amount==1,
            "live Shield/Spear pair owns the Surrounded marker")?;
    }
    for enemy in state.enemies.iter().filter(|enemy|enemy.full_powers.iter().any(|power|power.id.0=="back_attack")) {
        require(matches!(enemy.enemy_id,ActorEnemyId::Full(crate::content::EnemyId::SpireShield|crate::content::EnemyId::SpireSpear))
            &&enemy.full_powers.iter().filter(|power|power.id.0=="back_attack").all(|power|power.state.amount==1),
            "Back Attack is a nonstacking Shield/Spear-only marker")?;
    }
    require(state.next_permanent_gain==u64::try_from(state.permanent_gains.len()).ok().and_then(|n|n.checked_add(1)).unwrap_or(0)
        &&state.permanent_gains.iter().enumerate().all(|(i,g)|g.ordinal==i as u64+1&&g.id==crate::content::CardId::Parasite&&g.upgrades==0)
        &&(state.full_runtime||state.permanent_gains.is_empty()),"permanent gain journal/frontier")?;
    require(state.attempted_action.is_none() && state.fault_selection.is_none(),
        "fault diagnostic capture without retained fault")?;
    require(state.current.is_none(), "interrupted current payload cannot resume")?;
    if let Some(owner)=&state.pending_time_warp{
        require(state.full_runtime&&state.phase==Phase::PlayerAction&&state.pending_selection.is_none()
            &&state.pending.iter().filter(|e|e.kind==EffectKind::TimeWarpEndTurn&&e.source==Source::Actor(Actor::Enemy(owner.clone()))).count()==1,
            "Time Warp request requires its owned barrier before a ready boundary")?;
    }else{require(!state.pending.iter().any(|e|e.kind==EffectKind::TimeWarpEndTurn),"Time Warp barrier requires request custody")?;}
    validate_player(&state.player, state.full_runtime)?;
    super::cards::defect::validate_mutations(state)?;
    require(!state.player_full_powers.iter().any(|p|p.id.0=="focus"),"Focus has one character owner")?;
    require(state.character.orb_slots.iter().flatten().all(|orb|(orb.kind==super::OrbKind::Dark)==orb.dark_damage.is_some()),"orb payload kind ownership")?;
    require(state.character.orb_slots.len() <= 10 && (-999..=999).contains(&state.character.focus),
        "character runtime bounds")?;
    require(if state.full_runtime { state.card_rng.as_ref().is_some_and(|rng|
        rng.id().domain() == Domain::RunCombatCardRandom && rng.id().scope().len() == 1) }
        else { state.card_rng.is_none() }, "card random stream mode/domain")?;
    validate_powers(&state.player.powers, None, state, &Actor::Player)?;
    require(valid_runtime_full_powers(&state.player_full_powers, state, &Actor::Player), "full player powers")?;
    let combust_amount=state.player_full_powers.iter().find(|power|power.id.0=="combust"&&power.state.amount>0)
        .map(|power|power.state.amount);
    let valid_combust_custody=match (combust_amount,state.combust){
        (None,None)=>true,
        (Some(amount),Some(power)) if power.copies>0=>{
            let copies=i32::from(power.copies);let minimum=5*copies;let maximum=7*copies;
            minimum<=amount&&amount<=maximum&&(amount-minimum)%2==0
        }
        _=>false,
    };
    require(valid_combust_custody,"Combust typed stack custody/5-or-7 source sum")?;
    super::enemies::act2::collector::validate_slots(state)?;
    super::enemies::act3::reptomancer::validate_slots(state)?;
    super::enemies::act2::stasis::validate_custody(state)?;
    require(if state.full_runtime {
        !state.enemies.is_empty() && u64::try_from(state.enemies.len()).is_ok()
            && state.enemies.iter().filter(|enemy|
                enemy.life == super::ActorLife::Active && enemy.hp > 0).count() <= 9
            && (state.phase == Phase::Terminal || state.enemies.iter().any(|enemy|
                enemy.life == super::ActorLife::HalfDead || enemy.life == super::ActorLife::Active && enemy.hp > 0))
    } else { state.enemies.len() == 1 }, "runtime active/stored enemy count")?;
    if state.full_runtime {
        let mut handles=BTreeSet::new();let mut live_slots=BTreeSet::new();
        require(state.actor_slots.len()==state.enemies.len(),"logical slot membership")?;
        for enemy in &state.enemies {
            let slot=state.actor_slots.get(&enemy.instance_id).ok_or_else(||InputError::Invariant("actor logical slot missing".into()))?;
            require(handles.insert(&enemy.instance_id)&&*slot<9,"unique stored actor/logical slot bounds")?;
            if enemy.life==super::ActorLife::Active&&enemy.hp>0{require(live_slots.insert(slot),"unique living logical slots")?;}
        }
        require(state.spawn_progress.is_none(),"unfinished summon cannot reach a ready boundary")?;
    }
    for e in &state.enemies {
        require((0..=e.max_hp).contains(&e.hp) && (0..=999).contains(&e.block), "enemy bounds")?;
        match &e.enemy_id {
            ActorEnemyId::Legacy(kind) => {
                require(!state.full_runtime && e.life == super::ActorLife::Active
                    && enemy_bounds(*kind).contains(&e.max_hp), "legacy enemy bounds")?;
                validate_powers(&e.powers, Some(*kind), state, &Actor::Enemy(e.instance_id.clone()))?;
                let intent = e.intent_id.legacy().ok_or_else(|| InputError::Invariant("legacy intent missing".into()))?;
                let selected = e.selected_move.legacy().ok_or_else(|| InputError::Invariant("legacy selected move missing".into()))?;
                require(supports_move_for_turn(*kind, intent) && supports_move_for_turn(*kind, selected), "enemy moves")?;
                let history = e.move_history.iter().map(ActorIntentId::legacy).collect::<Option<Vec<_>>>()
                    .ok_or_else(|| InputError::Invariant("legacy history contains full intent".into()))?;
                require(history.first() == Some(&first_move(*kind)) && history.last() == Some(&selected)
                    && history.iter().all(|id| supports_move_for_turn(*kind, *id)), "selected history")?;
                if *kind == EnemyKind::Cultist { require(history.iter().skip(1).all(|id| *id == MoveId::Attack), "Cultist history")?; }
                let bases = base_damage(*kind);
                require(e.damage_entries.len() == bases.len(), "damage entry membership")?;
                for (id, base) in bases {
                    let entry = e.damage_entries.get(&id).ok_or_else(|| InputError::Invariant("missing damage entry".into()))?;
                    require(entry.base == base.base && (0..=1515).contains(&entry.output), "damage entry bounds")?;
                }
                require(e.full_powers.is_empty() && e.full_damage_entries.is_empty() && e.full_ai_rng.is_none(), "legacy-only actor state")?;
                require(e.full_memory.is_none(), "legacy-only actor memory")?;
            }
            ActorEnemyId::Full(enemy_id) => {
                require(state.full_runtime && (1..=999).contains(&e.max_hp), "full enemy identity/HP")?;
                if matches!(state.phase,Phase::Decision|Phase::Selection|Phase::Terminal){require(!matches!(e.full_memory,Some(super::EnemyMemory::WrithingMass{parasite_pending:true,..})),"quiescent pending permanent obtain")?;}
                if e.life==ActorLife::HalfDead {
                    let dark=*enemy_id==crate::content::EnemyId::Darkling&&matches!(e.intent_id.as_str(),"darkling_regrowing"|"darkling_reincarnate");
                    let awake=*enemy_id==crate::content::EnemyId::AwakenedOne&&e.intent_id.as_str()=="awa_rebirth"&&matches!(e.full_memory,Some(super::EnemyMemory::AwakenedOne{phase:super::enemies::AwakenedPhase::Rebirth,..}));
                    require(e.hp==0&&(dark||awake),"qualified ready HalfDead phase")?;
                }
                if let Some(super::EnemyMemory::Darkling{center,..})=&e.full_memory {
                    require(*center==(state.actor_slots.get(&e.instance_id)==Some(&1)),"Darkling immutable center identity")?;
                }
                require(e.powers.is_empty() && e.damage_entries.is_empty()
                    && e.full_ai_rng.is_some(), "full-only actor stream ownership")?;
                require(e.life != super::ActorLife::Replaced || e.hp == 0,
                    "replaced actor is retired at zero HP")?;
                if super::enemies::act3::supports(*enemy_id)||matches!(e.enemy_id, ActorEnemyId::Full(crate::content::EnemyId::Cultist | crate::content::EnemyId::JawWorm
                    | crate::content::EnemyId::GremlinNob | crate::content::EnemyId::LouseRed
                    | crate::content::EnemyId::LouseGreen | crate::content::EnemyId::SlimeBoss
                    | crate::content::EnemyId::Lagavulin | crate::content::EnemyId::Sentry | crate::content::EnemyId::Guardian | crate::content::EnemyId::Hexaghost
                    | crate::content::EnemyId::SphericGuardian | crate::content::EnemyId::Byrd | crate::content::EnemyId::Chosen | crate::content::EnemyId::Snecko
                    | crate::content::EnemyId::Centurion | crate::content::EnemyId::Mystic
                    | crate::content::EnemyId::GremlinLeader | crate::content::EnemyId::GremlinMad | crate::content::EnemyId::GremlinSneaky | crate::content::EnemyId::GremlinFat | crate::content::EnemyId::GremlinShield | crate::content::EnemyId::GremlinWizard
                    | crate::content::EnemyId::ShelledParasite | crate::content::EnemyId::SnakePlant | crate::content::EnemyId::Looter | crate::content::EnemyId::Mugger | crate::content::EnemyId::FungiBeast | crate::content::EnemyId::SlaverBlue | crate::content::EnemyId::Taskmaster | crate::content::EnemyId::SlaverRed | crate::content::EnemyId::BookOfStabbing | crate::content::EnemyId::Champ | crate::content::EnemyId::Collector | crate::content::EnemyId::TorchHead | crate::content::EnemyId::BronzeAutomaton | crate::content::EnemyId::BronzeOrb | crate::content::EnemyId::CorruptHeart)) {
                     require(e.full_memory.as_ref().is_some_and(|memory| memory.valid_for(*enemy_id)),
                         "supported full actor memory/configuration")?;
                 }
                   if super::enemies::act4::supports(*enemy_id) {
                      require(e.full_memory.as_ref().is_some_and(|memory|memory.valid_for(*enemy_id))
                          && super::enemies::act4::shield_spear::valid_intent(*enemy_id,e.intent_id.as_str()),
                          "Shield/Spear memory and selected intent")?;
                      let selections=match e.full_memory.as_ref(){
                          Some(super::EnemyMemory::SpireShield{selections}|super::EnemyMemory::SpireSpear{selections})=>*selections,
                          _=>return Err(InputError::Invariant("Shield/Spear typed memory missing".into())),
                      };
                       let history=e.move_history.iter().map(|intent|match intent{
                           ActorIntentId::Full(id)=>Some(*id),_=>None,
                       }).collect::<Option<Vec<_>>>();
                       require(usize::try_from(selections).ok()==Some(e.move_history.len())
                           &&history.as_deref().is_some_and(|history|super::enemies::history_admits(*enemy_id,history)),
                           "Shield/Spear selection memory/history correspondence")?;
                   }
                let heart=*enemy_id==crate::content::EnemyId::CorruptHeart;
                require((heart||!e.full_powers.iter().any(|power|power.id.0=="invincible"))
                    &&e.full_powers.iter().filter(|power|power.id.0=="invincible").all(|power|(0..=300).contains(&power.state.amount))
                    &&(!heart||e.full_powers.iter().any(|power|power.id.0=="invincible")),
                    "Invincible is Heart-owned and bounded by its A0 allowance")?;
                 require(valid_runtime_full_powers(&e.full_powers, state, &Actor::Enemy(e.instance_id.clone())), "full enemy powers")?;
                 let intent = match &e.intent_id { ActorIntentId::Full(id) => *id, _ => return Err(InputError::Invariant("legacy intent in full actor".into())) };
                let selected = match &e.selected_move { ActorIntentId::Full(id) => *id, _ => return Err(InputError::Invariant("legacy selection in full actor".into())) };
                 require(intent == selected && e.move_history.last() == Some(&ActorIntentId::Full(selected))
                     && e.move_history.iter().all(|id| matches!(id, ActorIntentId::Full(_))), "full intent history")?;
                if heart {
                    let history=e.move_history.iter().map(|id|match id{ActorIntentId::Full(id)=>*id,_=>unreachable!()}).collect::<Vec<_>>();
                    let memory=match e.full_memory.as_ref(){
                        Some(super::enemies::EnemyMemory::CorruptHeart{selection_count,first_attack,buff_count,last_buff_selection})=>Some((*selection_count,*first_attack,*buff_count,*last_buff_selection)),
                        _=>None,
                    };
                    let shape=memory.is_some_and(|(count,first_attack,buffs,last_buff)|{
                        if history.len()!=count as usize+1||!super::enemies::history_admits(*enemy_id,&history) {return false}
                        if count==0 {return intent.as_str()=="heart_debilitate"&&first_attack.is_none()&&buffs==0&&last_buff.is_none()}
                        let latest_first=history.get(1+((count as usize-1)/3)*3).map(|id|id.as_str());
                        let first_matches=match (latest_first,first_attack){(Some("heart_blood_shots"),Some(true))|(Some("heart_echo"),Some(false))=>true,_=>false};
                        let buffs_correspond=buffs<=count/3&&match (buffs,last_buff){
                            (0,None)=>true,
                            (n,Some(selection)) if n>0=>selection==n.saturating_mul(3).saturating_sub(1)
                                &&history.get(selection as usize+1).is_some_and(|id|id.as_str()=="heart_buff"),
                            _=>false,
                        };
                        first_matches&&matches!(intent.as_str(),"heart_blood_shots"|"heart_echo"|"heart_buff")&&buffs_correspond
                    });
                    require(shape,"Corrupt Heart typed selection memory/history/intent correspondence")?;
                }
                let ascension = state.ascension;
                let bases = supported_full_damage(*enemy_id, ascension);
                require(e.full_damage_entries.len() == bases.len(), "full damage entry membership")?;
                for (id, base) in bases {
                    let entry = e.full_damage_entries.get(&id).ok_or_else(|| InputError::Invariant("missing full damage entry".into()))?;
                    let louse_bite = matches!(enemy_id, crate::content::EnemyId::LouseRed | crate::content::EnemyId::LouseGreen)
                        && id == super::FullIntentId::Bite;
                    let divider=if *enemy_id==crate::content::EnemyId::Hexaghost&&id.as_str()=="divider"{match e.full_memory {Some(super::EnemyMemory::Hexaghost{divider_base,..})=>Some(divider_base.unwrap_or(1)),_=>None}}else{None};
                    let darkling_nip=*enemy_id==crate::content::EnemyId::Darkling&&id.as_str()=="darkling_nip";
                    let transient_base=match e.full_memory{Some(super::EnemyMemory::Transient{base,turns}) if id.as_str()=="transient_attack"=>{
                        require(super::enemies::ascension::transient_base_valid(turns,base,ascension),"Transient base at the combat ascension")?;Some(base)},_=>None};
                    let head_base=match e.full_memory{Some(super::EnemyMemory::GiantHead{count}) if id.as_str()=="head_time"=>Some(super::enemies::ascension::giant_head_time_base(count,ascension)),_=>None};
                    require((if louse_bite { let (lo,hi)=super::enemies::ascension::louse_bite_range(ascension); (lo..=hi).contains(&entry.base) } else if darkling_nip {let (lo,hi)=super::enemies::ascension::darkling_nip_range(ascension);(lo..=hi).contains(&entry.base)&&matches!(e.full_memory,Some(super::EnemyMemory::Darkling{nip,..}) if nip==entry.base)} else { entry.base == head_base.or(transient_base).or(divider).unwrap_or(base.base) })
                        && (0..=30_012).contains(&entry.output), "full damage bounds")?;
                }
            }
        }
        let maximum=if state.full_runtime{30_012}else{1515};
        require(e.intent_damage.map_or(true, |n| (0..=maximum).contains(&n)), "intent damage bounds")?;
        let has_damage = match &e.intent_id {
            ActorIntentId::Legacy(id) => e.damage_entries.contains_key(id),
            ActorIntentId::Full(id) => e.full_damage_entries.contains_key(id),
        };
        require(e.intent_damage.is_some() == has_damage, "published intent damage shape")?;
    }
    validate_rng(&state.rng, &state.enemies[0].instance_id, state.full_runtime)?;
    let owned = validate_cards(&state.piles, state.in_play.as_ref(),state.stasis.values().chain(&state.played_powers).chain(&state.inactive_cards)
        .chain(state.queued_autoplay.values()),if state.full_runtime{super::model::ISSUED_COMBAT_CARDS_LIMIT as usize}else{LEGACY_CARD_LIMIT})?;
    require(owned.len() == state.card_ids_issued.len()
        && owned.iter().all(|id| state.card_ids_issued.contains(id)), "issued card ownership completeness")?;
    super::cards::validate_silent_nightmare_templates(state)?;
    require(state.played_powers.is_empty()||state.full_runtime&&state.played_powers.iter().all(|card|card.full().is_some_and(|c|crate::content::Catalog::standard().card(c.id).is_some_and(|d|d.card_type==crate::content::CardType::Power))),"resolved Power zone mode/type")?;
    require(state.inactive_cards.is_empty()||state.full_runtime,"inactive card custody runtime")?;
    for card in state.piles.all(state.in_play.as_ref()).chain(state.stasis.values()).chain(&state.played_powers).chain(&state.inactive_cards)
        .chain(state.queued_autoplay.values()) {
        if let Some(live) = card.full() {
            require(state.full_runtime && super::card_state::handle(live.instance) == card.handle(),
                "full card instance identity/mode")?;
            let max_combat_reduction=if live.id==crate::content::CardId::BloodForBlood&&live.upgrades>0{3}else{4};
            require((-99..=99).contains(&live.local.temporary_cost)
                && live.local.randomized_cost.is_none_or(|cost|(-99..=99).contains(&cost))
                && (0..=max_combat_reduction).contains(&live.local.combat_cost_reduction)
                && (live.id==crate::content::CardId::BloodForBlood || live.local.combat_cost_reduction==0),
                "temporary/persistent card cost bounds")?;
            if let CombatCardRef::Permanent(instance) = live.origin {
                require(instance == live.instance, "permanent card origin")?;
            }
        } else {
            require(!state.full_runtime, "legacy card in full combat")?;
        }
    }
    require(state.public.revealed_order.iter().all(|id| state.card_ids_issued.contains(id)), "public reveal owner")?;
    require(state.public.known_draw.len()<=state.piles.draw.len()
        &&state.public.known_draw.iter().enumerate().all(|(i,id)|state.piles.draw.iter().rev().nth(i).is_some_and(|card|card.handle()==*id)),
        "known draw top prefix remains actual and ordered")?;
    require(state.public.known_draw_bottom.len()<=state.piles.draw.len()
        &&state.public.known_draw_bottom.iter().enumerate().all(|(i,id)|state.piles.draw.get(i).is_some_and(|card|card.handle()==*id)),
        "known draw bottom prefix remains actual and ordered")?;
    for effect in &state.pending { validate_effect(effect, state)?; }
    let quiet = state.pending.is_empty() && state.in_play.is_none();
    match state.phase {
        Phase::Decision => {
            require(quiet && state.player.hp > 0 && state.enemies.iter().any(|e|
                e.life == super::ActorLife::HalfDead || e.life == super::ActorLife::Active && e.hp > 0), "live quiescent decision")?;
            let vulnerable_factor=super::effects::player_vulnerable_factor(state);
            for e in state.enemies.iter().filter(|e|
                e.life == super::ActorLife::Active && e.hp > 0) {
            require(e.intent_id == e.selected_move, "decision published move")?;
            for entry in e.damage_entries.values().chain(e.full_damage_entries.values()) {
                let paper_krane=state.item_context.as_ref().is_some_and(|items|
                    (items.m15_profile()||items.complete_items())&&items.owns_relic(crate::content::RelicId::PaperKrane));
                let expected = super::effects::refreshed_damage_with_vulnerable_factor(entry.base, &e.powers, &e.full_powers,
                    &state.player.powers, &state.player_full_powers,
                    state.character.stance == super::characters::Stance::Wrath, state.full_runtime,
                    state.full_runtime&&super::effects::back_attack_active(state,e),paper_krane,vulnerable_factor)?;
                require(entry.output == expected, "decision refreshed damage")?;
            }
            let damage = match &e.intent_id {
                ActorIntentId::Legacy(id) => e.damage_entries.get(id).map(|d| d.output),
                ActorIntentId::Full(id) => e.full_damage_entries.get(id).map(|d| d.output),
            };
            require(e.intent_damage == damage, "decision published damage")?;
            }
        }
        Phase::Terminal => {
            // Lethality prunes FinishCard: the lethal card keeps its in-play owner.
            require(state.pending.is_empty(), "terminal cleanup work")?;
            require(state.hp_after_cleanup == Some(state.player.hp), "terminal cleanup HP")?;
            match state.outcome {
                Some(Outcome::Victory|Outcome::Escaped) => {
                    require((state.outcome==Some(Outcome::Escaped)&&state.silent.smoked||super::enemies::act2::combat_victory_ready(state))
                        && state.player.hp > 0, "victory actors")?;
                    let before = state.hp_before_healing.ok_or_else(|| InputError::Invariant("missing prehealing HP".into()))?;
                    require((1..=state.player.max_hp).contains(&before)
                        && if state.full_runtime {
                            let amount=state.item_context.as_ref().map_or(0,|items|{
                                let base=if items.owns_relic(crate::content::RelicId::BlackBlood){12}else if items.owns_relic(crate::content::RelicId::BurningBlood){6}else{0};
                                crate::items::ordinary_heal_amount_in_room(items.relics(),base,items.heal_room())
                            });
                            let repair=state.player_full_powers.iter().find(|power|power.id.0=="repair").map_or(0,|power|power.state.amount.max(0));
                            let repair=state.item_context.as_ref().map_or(repair,|items|crate::items::ordinary_heal_amount_in_room(items.relics(),repair,items.heal_room()));
                            (i64::from(before)+i64::from(amount)+i64::from(repair)).min(i64::from(state.player.max_hp))==i64::from(state.player.hp)
                        }
                           else { (i64::from(before) + 6).min(i64::from(state.player.max_hp)) == i64::from(state.player.hp) },
                        "victory healing")?;
                }
                Some(Outcome::Death) => require(state.player.hp == 0 && (state.full_runtime || state.enemies.iter().any(|e|
                    e.life == super::ActorLife::Active && e.hp > 0))
                    && state.hp_before_healing == Some(0), "death HP")?,
                None => return Err(InputError::Invariant("terminal outcome missing".into())),
            }
        }
        Phase::Selection if state.watcher.stance_choice.is_some()=>{super::cards::watcher::validate_choice(state)?;},
        Phase::Selection if state.silent.card_offer.is_some()=>{
            let offer=state.silent.card_offer.as_ref().expect("offer phase guarded");
            let wish_choices=super::card_offers::is_retained_wish_offer(state,offer);
            require(state.pending_selection.is_none()&&offer.resume!=Phase::Selection&&offer.resume!=Phase::Terminal,
                "generated offer has one suspended parent")?;
            super::card_offers::validate_owner(state,&offer.source)?;
            require(offer.cards.len()==3&&(1..=2).contains(&offer.copies)
                &&offer.cards.iter().enumerate().all(|(index,id)|!offer.cards[..index].contains(id)
                    &&crate::content::Catalog::standard().card(*id).is_some_and(|definition|matches!(definition.card_type,
                        crate::content::CardType::Attack|crate::content::CardType::Skill|crate::content::CardType::Power))
                    &&(super::card_state::generated(*id,CardInstanceId(0),0).is_some()
                        ||wish_choices&&crate::content::watcher::M25_WATCHER_CHOICES.contains(id))),"generated offer retained shape")?;
        }
        Phase::Selection => validate_open_selection(state)?,
        _ => {
            require(!state.pending.is_empty(), "busy continuation missing")?;
            require(state.in_play.is_none() || state.phase == Phase::PlayerAction, "in-play phase")?;
            if state.in_play.is_some() {
                require(state.pending.iter().any(|w| matches!(&w.kind,
                    EffectKind::FinishCard | EffectKind::Terminal(_))), "in-play continuation missing")?;
            }
            if state.player.hp == 0 || super::enemies::act2::combat_victory_ready(state) {
                require(state.full_runtime || !(state.player.hp == 0 && super::enemies::act2::combat_victory_ready(state)), "unsupported simultaneous lethality")?;
                let outcome = if state.player.hp == 0 { Outcome::Death } else { Outcome::Victory };
                require(state.pending.iter().any(|w| w.kind == EffectKind::Terminal(outcome)), "lethal pending terminal work")?;
            }
        }
    }
    if let Some(selection) = &state.pending_selection {
        require(state.phase==Phase::Selection,"selection phase owner")?;
        if let SelectionParent::Card(parent)=&selection.parent{
            require(state.in_play.as_ref().map(OwnedCard::handle).as_ref()==Some(parent),"selection retains exact in-play parent")?;
        }
        require(match (&selection.parent,selection.operation){
            (SelectionParent::EndTurn{turn},SelectionOperation::Retain)=>state.full_runtime&&*turn==state.turn
                &&selection.source_zone==SelectionSourceZone::Hand&&selection.disposition==SelectionDisposition::Hand
                &&selection.minimum==0&&state.in_play.is_none()
                &&state.pending.iter().filter(|effect|effect.kind==EffectKind::DiscardHand).count()==1,
            (SelectionParent::EndTurn{..},_)=>false,
            (SelectionParent::Relic(crate::content::RelicId::GamblingChip),SelectionOperation::Move(SelectionDisposition::Discard))=>true,
            (SelectionParent::Relic(_),_)=>false,
            (_,SelectionOperation::Retain)=>false,
            _=>true,
        },"retain selection operation and EndTurn parent agree")?;
        super::cards::watcher::validate_selection(state,selection)?;
        validate_blue_selection(state,selection)?;
        if selection.operation==SelectionOperation::RetrieveMemories {
            require(matches!(selection.parent,SelectionParent::Potion{id:crate::content::PotionId::LiquidMemories,..})
                &&selection.source_zone==SelectionSourceZone::Discard&&selection.disposition==SelectionDisposition::Hand
                &&(1..=2).contains(&selection.minimum)&&selection.minimum==selection.maximum
                &&selection.candidates.len()>selection.maximum,
                "Liquid Memories selection is mandatory from its captured discard candidates")?;
        }
        if matches!(selection.parent,SelectionParent::Potion{id:crate::content::PotionId::GamblersBrew,..}) {
            require(selection.operation==SelectionOperation::Move(SelectionDisposition::Discard)
                &&selection.source_zone==SelectionSourceZone::Hand&&selection.disposition==SelectionDisposition::Discard
                &&selection.minimum==0&&selection.maximum==selection.candidates.len(),
                "Gambler's Brew selection retains its optional manual-discard range")?;
        }
        if matches!(selection.parent,SelectionParent::Relic(crate::content::RelicId::GamblingChip)) {
            require(selection.operation==SelectionOperation::Move(SelectionDisposition::Discard)
                &&selection.source_zone==SelectionSourceZone::Hand&&selection.disposition==SelectionDisposition::Discard
                &&selection.minimum==0&&selection.maximum==selection.candidates.len()
                &&selection.candidates==state.piles.hand.iter().map(OwnedCard::handle).collect::<Vec<_>>(),
                "Gambling Chip retains its optional manual-discard range")?;
        }
        if selection.operation==SelectionOperation::NightmareCapture {
            require(state.full_runtime&&selection.source_zone==SelectionSourceZone::Hand
                &&selection.disposition==SelectionDisposition::Hand&&selection.minimum==1&&selection.maximum==1
                &&matches!((&selection.parent,&state.in_play),
                    (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                        &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Nightmare))
                &&state.next_nightmare_installation_id!=0
                &&state.next_nightmare_installation_id.checked_add(1).is_some(),
                "Nightmare capture selection requires its current actual owner and one real hand card")?;
        }
        if selection.operation==SelectionOperation::Setup {
            require(state.full_runtime&&selection.source_zone==SelectionSourceZone::Hand
                &&selection.disposition==SelectionDisposition::DrawTop&&selection.minimum==1&&selection.maximum==1
                &&matches!((&selection.parent,&state.in_play),
                    (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                        &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Setup)),
                "Setup selection requires its current owner and one remaining hand instance")?;
        }
        if selection.operation==SelectionOperation::Bottomdeck {
            let upgraded=state.in_play.as_ref().and_then(OwnedCard::full).is_some_and(|card|card.upgrades>0);
            require(state.full_runtime&&selection.source_zone==SelectionSourceZone::Hand
                &&selection.disposition==SelectionDisposition::DrawTop
                &&selection.minimum==if upgraded{0}else{1}
                &&selection.maximum==if upgraded{selection.candidates.len()}else{1}
                &&matches!((&selection.parent,&state.in_play),
                    (SelectionParent::Card(parent),Some(owner)) if parent==&owner.handle()
                        &&owner.full().is_some_and(|card|card.id==crate::content::CardId::Forethought)),
                "Forethought bottomdeck selection requires its current owner and ordered hand candidates")?;
        }
        require(!selection.candidates.is_empty(), "pending selection has eligible choices")?;
        let zone_pile=match selection.source_zone{SelectionSourceZone::Hand=>&state.piles.hand,SelectionSourceZone::Draw=>&state.piles.draw,
            SelectionSourceZone::Discard=>&state.piles.discard,SelectionSourceZone::Exhaust=>&state.piles.exhaust};
        require(selection.candidates.iter().all(|candidate|zone_pile.iter().any(|card|card.handle()==*candidate)
                &&state.in_play.as_ref().map(OwnedCard::handle).as_ref()!=Some(candidate)),
            "selection candidates remain uniquely owned")?;
        require(selection.minimum<=selection.maximum&&selection.maximum>0&&selection.maximum<=selection.candidates.len()
            &&selection.selected.len()<=selection.maximum
            &&(selection.minimum!=selection.maximum||selection.selected.len()<selection.maximum||super::cards::watcher::modal(selection.operation))
            && selection.selected.iter().enumerate().all(|(index, id)|
                selection.candidates.contains(id) && !selection.selected[..index].contains(id)
                    &&zone_pile.iter().any(|card|card.handle()==*id)),
            "selection ordered progress")?;
    }
    if let Some(retain)=&state.temporary_retain{
        require(state.full_runtime&&retain.turn==state.turn
            &&(state.pending.iter().filter(|effect|effect.kind==EffectKind::DiscardHand).count()
                +(if state.current.as_ref().is_some_and(|effect|effect.kind==EffectKind::DiscardHand){1}else{0})==1)
            &&retain.cards.iter().all(|handle|state.piles.hand.iter().any(|card|card.handle()==*handle
                &&card.full().is_some_and(|live|!live.local.ethereal))),
            "temporary retain handles belong to this live turn's pre-discard hand")?;
    }
    if state.phase != Phase::Terminal {
        require(state.outcome.is_none() && state.hp_before_healing.is_none()
            && state.hp_after_cleanup.is_none(), "premature terminal values")?;
    }
    Ok(())
}

/// Convert checked payload errors without replacing the first fault or another
/// stream's progress. Future random owners use this same boundary.
pub(super) fn retain_error(state: &mut State, error: EffectError) {
    use super::model::mark_fault;
    use super::rng::RngError;
    if state.fault.is_some() { return; }
    let (kind, message) = match error {
        EffectError::Invalid(InputError::Bound(bound)) => (FaultKind::Bound(bound), bound.to_string()),
        EffectError::Invalid(InputError::Unsupported(message)) => (FaultKind::Unsupported, message),
        EffectError::Invalid(InputError::Invariant(message)) |
        EffectError::Random(RngError::Invalid(message)) => (FaultKind::Invariant, message),
        EffectError::Random(RngError::Exhausted { state: latest }) => {
            let mut summon_owned=false;
            if let Some(progress)=state.spawn_progress.as_mut(){
                for owned in [&mut progress.constructor_rng,&mut progress.latest_child_rng]{
                    if owned.id()==latest.id()&&owned.key()==latest.key()&&latest.word_index()>=owned.word_index(){*owned=latest.clone();summon_owned=true;break;}
                }
            }
            if summon_owned{mark_fault(state,FaultKind::RngExhausted,"owned summon child stream exhausted".into());return;}
            if let Some(stream)=state.card_rng.as_mut().filter(|stream|stream.id()==latest.id()){
                if stream.key()==latest.key()&&latest.word_index()>=stream.word_index(){
                    *stream=latest;mark_fault(state,FaultKind::RngExhausted,"owned full card-random stream exhausted".into());return;
                }
            }
            if let Some(progress) = state.replacement_progress.as_mut() {
                if let Some(owned) = progress.latest_child_rng.as_mut().filter(|owned|
                    owned.id() == latest.id() && owned.key() == latest.key()
                        && latest.word_index() >= owned.word_index()) {
                    *owned = latest;
                    mark_fault(state, FaultKind::RngExhausted,
                        "staged split child AI stream exhausted".into());
                    return;
                }
            }
            let mut full_owner = state.enemies.iter_mut().find_map(|enemy| enemy.full_ai_rng.as_mut()
                .filter(|stream| stream.id() == latest.id()));
            if let Some(stream) = full_owner.as_mut() {
                if stream.key() == latest.key() && latest.word_index() >= stream.word_index() {
                    **stream = latest;
                    mark_fault(state, FaultKind::RngExhausted, "owned full enemy AI stream exhausted".into());
                    return;
                }
            }
            let owned = if latest.id() == state.rng.shuffle.id() {
                Some(&mut state.rng.shuffle)
            } else if latest.id() == state.rng.enemy_ai.id() {
                Some(&mut state.rng.enemy_ai)
            } else { None };
            match owned {
                Some(stream) if stream.key() == latest.key()
                    && latest.word_index() >= stream.word_index() => {
                    *stream = latest;
                    (FaultKind::RngExhausted, "owned random stream exhausted".into())
                }
                _ => (FaultKind::Invariant, "exhaustion stream identity/key/cursor mismatch".into()),
            }
        }
    };
    mark_fault(state, kind, message);
}

pub(super) fn dispatch_one(state: &mut State) {
    use super::model::mark_fault;
    if state.fault.is_some() { return; }
    if state.current.is_some() {
        mark_fault(state, FaultKind::Invariant, "interrupted current payload cannot retry".into());
        return;
    }
    let Some(effect) = state.pending.pop_front() else { return; };
    state.current = Some(effect);
    // The attempted 100,000th dispatch is recorded, but never executes payload.
    if state.resolved_effects >= 100000 {
        mark_fault(state, FaultKind::Invariant, "dispatch count already exhausted".into());
        return;
    }
    state.resolved_effects += 1;
    if state.resolved_effects == 100000 {
        mark_fault(state, FaultKind::EffectGuard, "effect dispatch limit".into());
        return;
    }
    // Clone only the selected data-only work, never the combat. Keeping the owner
    // in current protects it from front insertion and preserves failures verbatim.
    let effect = state.current.as_ref().unwrap().clone();
    // M40c: the fail-closed hidden-move monitor (only under hidden intents with public knowledge; never read by rules).
    let before=super::hidden_moves::snapshot(state);
    match super::effects::apply_effect(state, &effect) {
        Ok(()) => state.current = None,
        Err(error) => retain_error(state, error),
    }
    if let Some(before)=before { super::hidden_moves::observe(state, &effect, before); }
}

/// The open pending selection is owned by its parent and still suspends the
/// exact continuation recorded when it opened (one rule for every source).
fn validate_open_selection(state:&State)->Result<(),InputError>{
    if state.watcher.stance_choice.is_some()||state.silent.card_offer.is_some(){return Ok(())}
    let selection=state.pending_selection.as_ref().ok_or_else(||InputError::Invariant("selection continuation absent".into()))?;
    require(state.phase==Phase::Selection,"selection phase owner")?;
    super::selection::validate_resume(state,&selection.resume)?;
    match &selection.parent{
        SelectionParent::Card(parent)=>require(state.in_play.as_ref().map(OwnedCard::handle).as_ref()==Some(parent)
            &&state.pending.iter().any(|effect|effect.kind==EffectKind::FinishCard),"card selection continuation ownership"),
        SelectionParent::Potion{slot,id}=>require(state.in_play.is_none()&&valid_potion_slot(state,*slot)
            &&(!matches!(id,crate::content::PotionId::Elixir|crate::content::PotionId::GamblersBrew|crate::content::PotionId::LiquidMemories)
                ||state.item_context.as_ref().and_then(|items|items.potions().get(*slot)).is_some_and(Option::is_none)),
            "potion selection has a valid consumed parent"),
        SelectionParent::Relic(crate::content::RelicId::GamblingChip)=>require(state.full_runtime&&state.in_play.is_none()
            &&selection.resume.phase==Phase::PlayerStart
            &&state.item_context.as_ref().is_some_and(|items|items.complete_items()
                &&items.owns_relic(crate::content::RelicId::GamblingChip)
                &&items.local(crate::content::RelicId::GamblingChip)==1),
            "Gambling Chip selection has its armed complete relic parent"),
        SelectionParent::Relic(_)=>Err(InputError::Invariant("unsupported relic selection parent".into())),
        SelectionParent::Power{turn,id}=>require(state.full_runtime&&*turn==state.turn&&power_selection_owner(state,selection,id),
            "power selection has its live owner"),
        SelectionParent::EndTurn{turn}=>require(state.full_runtime&&*turn==state.turn&&state.in_play.is_none()
            &&selection.resume.phase==Phase::EnemyTurn
            &&state.current.is_none()&&state.pending.iter().filter(|effect|effect.kind==EffectKind::DiscardHand).count()==1,
            "retain selection has a live EndTurn cleanup parent"),
    }
}

/// Turn-start powers own a selection suspending their PlayerStart queue;
/// Melange owns its relic Scry from whatever continuation it interrupted.
fn power_selection_owner(state:&State,selection:&PendingSelection,id:&FullPowerId)->bool{
    match id.0 {
        "tools_of_the_trade"|"foresight"=>state.in_play.is_none()&&selection.resume.phase==Phase::PlayerStart
            &&(id.0=="tools_of_the_trade"||super::cards::watcher::cards_active(state))
            &&state.player_full_powers.iter().any(|p|p.id==*id&&p.state.amount>0),
        "melange"=>selection.operation==SelectionOperation::Scry
            &&state.item_context.as_ref().is_some_and(|items|items.owns_relic(crate::content::RelicId::Melange)),
        _=>false,
    }
}

pub(super) fn resolve(state: &mut State) -> Transition { resolve_from(state, super::model::ResolveMarks::default()) }

/// Every caller of `resolve_from` returns its decision or selection to the combat's caller (a published boundary), except
/// the entry's pre-draw startup resolution, which uses `settle` directly. M34s-a a2 (main's ruling): the pre-roll
/// consistent sets narrow only at these published boundaries and at a move's execution.
pub(super) fn resolve_from(state: &mut State, marks: super::model::ResolveMarks) -> Transition {
    let transition=settle(state,marks);
    if matches!(transition.status,TransitionStatus::Decision|TransitionStatus::Selection){super::knowledge::observe_prerolls(state);}
    transition
}

/// Resolve the queue. A selection commit resumes with the once-per-resolution
/// marks its suspended resolution had already spent; a selection opened here
/// records the current marks in its suspension record.
fn settle(state: &mut State, mut marks: super::model::ResolveMarks) -> Transition {
    let suspended_on_entry=state.pending_selection.is_some();
    loop {
        if state.fault.is_some() { return Transition { status: TransitionStatus::Fault }; }
        if state.pending_selection.is_some()||state.silent.card_offer.is_some()||state.watcher.stance_choice.is_some() {
            if !suspended_on_entry{if let Some(selection)=state.pending_selection.as_mut(){selection.resume.marks=marks;}}
            return Transition { status: TransitionStatus::Selection };
        }
        if state.current.is_some() {
            dispatch_one(state);
            continue;
        }
        if !state.pending.is_empty() {
            dispatch_one(state);
            continue;
        }
        if !marks.hand_emptied&&hand_emptied_applies(state) {
            // M27 seam: hand-emptied
            let work=hand_emptied_work(state);
            marks.hand_emptied=true;
            if let Some(work)=work {
                let work=match work{Ok(work)=>work,Err(error)=>{retain_error(state,error.into());return Transition{status:TransitionStatus::Fault}}};
                if work.direct_strength!=0 {
                    if let Err(error)=super::powers::add_direct_strength(state,work.direct_strength){retain_error(state,error.into());return Transition{status:TransitionStatus::Fault}}
                }
                if let Err(error)=super::effects::queue_relic_work(state,work){retain_error(state,error);return Transition{status:TransitionStatus::Fault}}
                if !state.pending.is_empty(){continue}
            }
        }
        let status = match state.phase {
            Phase::Decision => TransitionStatus::Decision,
            Phase::Selection => TransitionStatus::Selection,
            Phase::Terminal => TransitionStatus::Terminal,
            _ => {
                super::model::mark_fault(state, FaultKind::Invariant, "resolution has no continuation".into());
                TransitionStatus::Fault
            }
        };
        return Transition { status };
    }
}

fn validate_blue_selection(state:&State,selection:&PendingSelection)->Result<(),InputError>{
    let (id,zone,count,disposition)=match selection.operation {
        SelectionOperation::HologramRetrieve=>(crate::content::CardId::Hologram,SelectionSourceZone::Discard,1,SelectionDisposition::Hand),
        SelectionOperation::SeekRetrieve=>(crate::content::CardId::Seek,SelectionSourceZone::Draw,
            if state.in_play.as_ref().and_then(OwnedCard::full).is_some_and(|card|card.upgrades>0){2}else{1},SelectionDisposition::Hand),
        SelectionOperation::Recycle=>(crate::content::CardId::Recycle,SelectionSourceZone::Hand,1,SelectionDisposition::Exhaust),
        _=>return Ok(()),
    };
    require(state.full_runtime&&selection.source_zone==zone&&selection.disposition==disposition
        &&selection.minimum==count&&selection.maximum==count
        &&matches!((&selection.parent,&state.in_play),(SelectionParent::Card(parent),Some(owner)) if owner.handle()==*parent&&owner.full().is_some_and(|card|card.id==id)),
        "blue selection source/zone/count")
}
