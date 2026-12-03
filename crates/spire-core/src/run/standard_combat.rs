//! M34s-a `standard-combat-v1` (design §4.4): one Standard combat entered from owned resources through the shared
//! Run owner (`from_validated_combat_resources`, `enter_owned`, the shared resolver). The Run is in the settlement-free
//! combat scope: the episode ends at the combat's own terminal; `settle_combat`, rewards and Run-level settlement
//! effects never run.
use super::*;
use crate::combat::enemies::{EncounterKind, A0_ENCOUNTER_SETUPS};
use crate::content::{CardType, Character, EncounterId, RelicId};
use crate::items::relic_effects::structural::BOTTLE_TYPES;

/// One owned Standard combat start. Resources are already owned: acquisition effects are not re-applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardCombatStart {
    pub character:Character, pub ascension:u8, pub encounter:EncounterId,
    /// Elite encounters only: the Emerald-key buff the original rolls at entry, named by the caller.
    pub burning:Option<BurningEliteBuff>,
    pub resources:AuthoredRunStart,
    /// M34s-c (PM ruling c0 (6)): each owned Bottled relic names its bottled deck instance (a bottle-eligible card, as
    /// the relic's pickup selection requires; innate as native), or `None` for an owned bottle with no card.
    pub bottled_cards:Vec<(RelicId,Option<u64>)>,
    /// M34s-c synthetic position (design §4.8), validated here and applied at entry.
    pub position:Option<crate::combat::position::Position>,
}

/// Why a combat-scope entry with a position failed: a Run error, or the position (typed; the Run is not usable then).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StandardStartError { Run(RunError), Position(crate::combat::position::PositionError) }

impl StandardCombatStart {
    /// The static position checks (design §4.8: before any state change).
    pub fn validate_position(&self)->Result<(),crate::combat::position::PositionError>{
        let Some(position)=&self.position else {return Ok(())};
        let (_,kind)=standard_combat_encounter(self.encounter).ok_or(crate::combat::position::PositionError::Input("encounter outside the Standard setup table"))?;
        position.validate(self.character,self.ascension,self.encounter,kind==EncounterKind::Elite,self.burning,&self.resources.deck)
    }
    /// PM ruling c0 (6): the bottle links (every owned bottle exactly once: an owned eligible deck instance, no shared card,
    /// or explicitly none).
    pub fn validate_bottled_cards(&self)->Result<(),&'static str>{
        for (bottle, _) in BOTTLE_TYPES.into_iter().filter(|(id, _)| self.resources.relics.contains(id)) {
            if self.bottled_cards.iter().filter(|(r,_)|*r==bottle).count()!=1{return Err("bottled_cards: an owned Bottled relic names exactly one bottled deck card")}
        }
        for (i,(relic,instance)) in self.bottled_cards.iter().enumerate(){
            if standard_combat_bottle_type(*relic).is_none()||!self.resources.relics.contains(relic){return Err("bottled_cards: relic is not an owned Bottled relic")}
            if self.bottled_cards[..i].iter().any(|(r,x)|r==relic||x.is_some()&&x==instance){return Err("bottled_cards: duplicated bottle or card")}
            // `None`: an owned bottle with no card (final review m1: native when no card was eligible at pickup, or the
            // bottled card was later removed, e.g. by Vampires).
            let Some(instance)=instance else {continue};
            let card=self.resources.deck.iter().find(|c|c.instance==*instance).ok_or("bottled_cards: card is not in the deck")?;
            if !crate::items::relic_effects::structural::bottle_eligible(*relic,card.id){return Err("bottled_cards: card is not eligible for this bottle")}
        }
        Ok(())
    }
}

/// The combat's own terminal (design §4.4): its outcome, the HP before and after the combat's end-of-combat hooks
/// (Burning Blood, Black Blood, Repair) and whether every enemy escaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatScopeTerminal { pub outcome:crate::combat::Outcome, pub hp_before_healing:u32, pub hp_after_cleanup:u32, pub all_enemies_escaped:bool }

struct OwnedStreamIdentity{act:u8,encounter:&'static str,visit:u64}
impl OwnedStreamIdentity{fn as_ref(&self)->crate::combat::belief::StreamIdentity<'static>{crate::combat::belief::StreamIdentity{act:self.act,encounter:self.encounter,visit:self.visit}}}

/// The Standard setup row of `encounter`: its setup act and kind (every row of the shared setup table).
pub fn standard_combat_encounter(encounter:EncounterId)->Option<(u8,EncounterKind)>{
    A0_ENCOUNTER_SETUPS.iter().find(|(id,_,_)|*id==encounter).map(|(_,act,kind)|(*act,*kind))
}

/// Card type required by an owned bottle's companion link, if any.
pub fn standard_combat_bottle_type(relic: RelicId) -> Option<CardType> {
    crate::items::relic_effects::structural::bottle_type(relic)
}

impl Run {
    /// Validate and own the resources of one Standard combat.
    pub fn prepare_standard_combat(start: StandardCombatStart, rng: RunRng) -> Result<Self, RunError> {
        Self::prepare_standard_combat_with_diagnostics(start, rng).map_err(|(error, _)| error)
    }

    /// Prepare a Standard combat, with a public-input diagnostic on validation errors.
    pub fn prepare_standard_combat_with_diagnostics(
        start: StandardCombatStart,
        rng: RunRng,
    ) -> Result<Self, (RunError, &'static str)> {
        let unsupported = |message| (RunError::Unsupported(message), message);
        if start.ascension > STANDARD_MAX_ASCENSION {
            return Err((RunError::InvalidAscension(start.ascension), "ascension: outside 0..=20"));
        }
        let (act, kind) = standard_combat_encounter(start.encounter)
            .ok_or_else(|| unsupported("encounter outside the Standard setup table"))?;
        if start.burning.is_some() && kind != EncounterKind::Elite {
            return Err(unsupported("burning requires an elite encounter"));
        }
        start.validate_bottled_cards().map_err(unsupported)?;
        start.validate_position().map_err(|_| unsupported("invalid synthetic position"))?;
        let CompleteCombatStart::Supplied(resources) = CompleteCombatStart::Supplied(start.resources)
            .normalized_standard(start.character, start.ascension)?;
        let next = resources.deck.iter().map(|c| c.instance).max().unwrap().checked_add(1)
            .ok_or_else(|| unsupported("permanent identity exhausted"))?;
        let mut run=Self::from_validated_combat_resources(RunConfig{character:start.character,ascension:start.ascension},resources,rng,next);
        run.state.authored_combat=false;run.state.act=act;run.state.room="StandardCombat";
        run.state.card_admission=CardAdmission::Complete;run.state.item_admission=ItemAdmission::Complete;
        run.state.relic_pools = Some(crate::items::relic_pools::build(&run.state, &[])
            .map_err(|error| (error, "invalid Standard combat entry resources"))?);
        run.state.combat_scope=Some(CombatScope{encounter:start.encounter,burning:start.burning});
        run.state.relic_cards=start.bottled_cards.iter().filter_map(|(r,i)|i.map(|i|(*r,i))).collect();
        run.state.combat_position=start.position.map(Box::new);
        Ok(run)
    }
    /// Enter the prepared combat once, through `enter_owned` (an encounter decided at entry stops at its terminal).
    pub fn enter_standard_combat(&mut self)->Result<RunTransition,RunError>{
        self.enter_standard_combat_position().map_err(|e|match e{StandardStartError::Run(e)=>e,StandardStartError::Position(_)=>RunError::Unsupported("synthetic position rejected")})
    }
    /// Enter once; with a position (M34s-c, design §4.8): the enemy fields go into setup before the opening roll, and the
    /// rest is applied at the native opening's main decision (`Combat::apply_position`, on a scratch copy). After a
    /// position error the Run must be discarded (the native combat has been entered).
    /// TEST-ONLY: install a position without validation (reaches the setup-override rejection path).
    #[cfg(test)]
    pub(crate) fn set_combat_position_for_test(&mut self,position:crate::combat::position::Position){self.state.combat_position=Some(Box::new(position));}
    pub fn enter_standard_combat_position(&mut self)->Result<RunTransition,StandardStartError>{
        let scope=self.state.combat_scope.ok_or(StandardStartError::Run(RunError::InvalidAction))?;
        if self.state.combat_progress.entered!=0{return Err(StandardStartError::Run(RunError::InvalidAction))}
        let (_,kind)=standard_combat_encounter(scope.encounter).ok_or(StandardStartError::Run(RunError::InvalidAction))?;
        let kind=match kind{EncounterKind::Monster=>MapNodeKind::Monster,EncounterKind::Elite=>MapNodeKind::Elite,EncounterKind::Boss=>MapNodeKind::Boss};
        let position=self.state.combat_position.take();
        let overrides=position.as_ref().map(|p|p.setup_overrides()).unwrap_or_default();
        // A setup override the rolled formation cannot take is a position rejection (final review I1), never a Run fault.
        // spire-k79: a supplied entry's deck plus opening generation stays within 999 (`STANDARD_SUPPLIED_ENTRY_IDENTITIES`).
        let transition=self.enter_owned_with_opening_limit(scope.encounter,CombatOrigin::Training{kind},&overrides,super::training::STANDARD_SUPPLIED_ENTRY_IDENTITIES).map_err(|e|match e{
            RunError::Unsupported(m) if !overrides.is_empty()&&[crate::combat::enemies::OVERRIDE_SLOT_ERROR,crate::combat::enemies::OVERRIDE_HP_ERROR].contains(&m)
                =>StandardStartError::Position(crate::combat::position::PositionError::Input(m)),
            e=>StandardStartError::Run(e),
        })?;
        if let Some(position)=position{
            let combat=self.state.combat.as_ref().ok_or(StandardStartError::Run(RunError::InvalidAction))?;
            let applied=combat.apply_position(&position,&self.state.deck).map_err(StandardStartError::Position)?;
            self.state.combat=Some(applied);
        }
        Ok(transition)
    }
    /// M34s-b b1 (design §4.6.3): the combat-scope transplant of the live combat — one positive list of the Run-side
    /// inputs the combat and its Standard view read (character, ascension, act, floor, room label, HP, gold, deck and
    /// permanent identity counter, keys, combat progress and identity, item admission and custody) plus an exact copy of
    /// the combat, in the settlement-free mode. Run-level hidden and progression state (Run RNG, map, room loop, pools,
    /// events, history, ledgers, Neow, selections) is absent by construction; the Run RNG is a fixed zero root, which
    /// no live combat action draws. No canonicalisation: `combat/belief.rs` canonicalises this copy.
    pub fn combat_scope(&self)->Result<Run,RunError>{
        if let Some(fault)=&self.state.fault{return Err(RunError::Faulted(fault.clone()))}
        if self.state.terminal.is_some(){return Err(RunError::Terminal)}
        let (Some(combat),Some(active))=(self.state.combat.as_ref(),self.state.active_combat.as_ref()) else {return Err(RunError::InvalidAction)};
        let s=&self.state;
        let profile=CreationProfile::experienced();
        let state=RunState{
            room_loop:None,reward_ledger:Default::default(),authored_combat:false,training_encounter:None,last_combat_checkpoint:None,
            combat_progress:s.combat_progress,active_combat:Some(active.clone()),last_combat:None,
            character:s.character,ascension:s.ascension,hp:s.hp,max_hp:s.max_hp,gold:s.gold,
            deck:s.deck.clone(),relics:s.relics.clone(),potions:s.potions.clone(),keys:s.keys,act:s.act,floor:s.floor,room:s.room,
            act4_enabled:true,neow_eligible:false,seen_bosses:profile.seen_bosses,stored_note:profile.stored_note,terminal:None,map:None,
            history:RunHistory::default(),relic_counters:s.relic_counters.clone(),combat:Some(combat.clone()),selected_neow:None,fault:None,
            last_selection:None,last_resumed_parent:None,rng:RunRng::new([0;32],crate::combat::rng::Partition::Test,0),pending:None,
            next_instance:s.next_instance,resume_count:0,card_admission:s.card_admission,item_admission:s.item_admission,relic_pools:None,
            relic_cards:s.relic_cards.clone(),potion_offset:0,card_rarity_offset:None,event_pools:None,potion_potencies:s.potion_potencies.clone(),
            we_meet_again:s.we_meet_again,combat_scope:Some(CombatScope{encounter:active.encounter,burning:None}),combat_position:None,
        };
        Ok(Run{state,candidates:vec![],next_choice:0})
    }
    /// M34s-b (design §4.6.3): the canonical public root of the live combat — the combat-scope transplant with the
    /// combat canonicalised (`combat/belief.rs`). Errors name a class of reason, never a value.
    pub fn public_root_run(&self)->Result<Run,crate::combat::belief::Unsupported>{
        use crate::combat::belief::Unsupported;
        if self.state.fault.is_some(){return Err(Unsupported::Faulted)}
        let mut root=self.combat_scope().map_err(|e|match e{RunError::Terminal=>Unsupported::Terminal,_=>Unsupported::NotAtDecision})?;
        let id=root.stream_identity().ok_or(Unsupported::NotAtDecision)?;
        let combat=root.state.combat.as_ref().unwrap().belief_canonical(id.as_ref())?;
        root.state.combat=Some(combat);
        Ok(root)
    }
    /// M34s-b (design §4.6.2): the world of sample `key` from this canonical root (`public_root_run`); its Run RNG root is
    /// research-derived as well, so nothing in the world derives from a gameplay key.
    pub fn belief_sample(&self,key:&[u8;32])->Result<Run,crate::combat::belief::Unsupported>{
        use crate::combat::belief::Unsupported;
        if self.state.combat_scope.is_none(){return Err(Unsupported::NotAtDecision)}
        let id=self.stream_identity().ok_or(Unsupported::NotAtDecision)?;
        let combat=self.state.combat.as_ref().ok_or(Unsupported::NotAtDecision)?.belief_sample(key,id.as_ref())?;
        let mut world=self.clone();
        world.state.rng=RunRng::new(crate::combat::rng::hmac_sha256(key,b"r2-run-rng"),crate::combat::rng::Partition::Test,0);
        world.state.combat=Some(combat);
        Ok(world)
    }
    /// The public knowledge of the live combat in normal form, as digest input bytes (design §4.6.3): the draw
    /// knowledge and every actor's pre-roll candidates. `None` without supported knowledge.
    pub fn public_knowledge_bytes(&self)->Option<Vec<u8>>{
        let combat=self.state.combat.as_ref()?;
        let (draw,prerolls)=combat.belief_support().ok()?;
        // M40c: under hidden intents the public hidden-move records join the knowledge (absent otherwise, so every
        // existing root keeps its bytes).
        match combat.hidden_move_knowledge(){
            Some(moves)=>Some(format!("{draw:?}\0{prerolls:?}\0{moves}").into_bytes()),
            None=>Some(format!("{draw:?}\0{prerolls:?}").into_bytes()),
        }
    }
    /// Final review I1: whether `action` picks a draw-pile copy chosen by hidden instance order
    /// (`Combat::pick_depends_on_hidden_order`); public.
    pub fn pick_depends_on_hidden_order(&self,action:&GameAction)->bool{
        let GameAction::Combat(crate::combat::CombatAction::SelectCard{instance})=action else{return false};
        self.state.combat.as_ref().is_some_and(|c|c.pick_depends_on_hidden_order(*instance))
    }
    /// M40a: the action a search branch applies for `action` when it picks among identical unpublished draw-pile copies and
    /// the pick can be made independent of hidden copy labels (`Combat::identical_pick_rank`); `None` where the branch keeps
    /// the action (or refuses it, `pick_depends_on_hidden_order`). `origin` is the branch's sample key and `ordinal` the
    /// number of actions it has accepted, so the research draw is deterministic, separate from every game stream and
    /// reproduced by replay. Public.
    pub fn resolve_identical_pick(&self,action:&GameAction,origin:&[u8;32],ordinal:u64)->Option<GameAction>{
        let GameAction::Combat(crate::combat::CombatAction::SelectCard{instance})=action else{return None};
        let label=[b"spire-gym-public-search-v1/identical-pick\0".as_slice(),&ordinal.to_be_bytes()].concat();
        let key=crate::combat::rng::hmac_sha256(origin,&label);
        let replacement=self.state.combat.as_ref()?.identical_pick_rank(*instance,&key)?;
        Some(GameAction::Combat(crate::combat::CombatAction::SelectCard{instance:replacement}))
    }
    /// The heap the live combat's draw knowledge retains (public: a function of the knowledge; final review I2 measurement).
    pub fn public_knowledge_heap_bytes(&self)->Option<usize>{self.state.combat.as_ref()?.draw_knowledge().ok().map(|k|k.heap_bytes())}
    fn stream_identity(&self)->Option<OwnedStreamIdentity>{
        let active=self.state.active_combat.as_ref()?;
        Some(OwnedStreamIdentity{act:self.state.act,encounter:active.encounter.as_str(),visit:active.visit})
    }
    /// Fuzz oracle only (never public): the live combat, for the a6 draw-knowledge support check.
    #[cfg(any(test, feature = "fuzz-diagnostics"))]
    pub fn fuzz_combat(&self)->Option<&crate::combat::Combat>{self.state.combat.as_ref()}
    /// Fuzz oracle only (never public): the live combat, mutable, for the M34s-b P2 perturbation check.
    #[cfg(any(test, feature = "fuzz-diagnostics"))]
    pub fn fuzz_combat_mut(&mut self)->Option<&mut crate::combat::Combat>{self.state.combat.as_mut()}
    /// The combat scope's terminal, once the combat has an outcome; `None` before, and outside a combat scope.
    pub fn combat_scope_terminal(&self)->Option<CombatScopeTerminal>{
        self.state.combat_scope?;
        let combat=self.state.combat.as_ref()?;
        // M41 (perf only): `public_full().outcome` is the combat's own outcome, so without one the result is `None`
        // whether or not the public view builds; skip building it.
        combat.outcome()?;
        let view=combat.public_full().ok()?;
        Some(CombatScopeTerminal{outcome:view.outcome?,hp_before_healing:u32::try_from(view.hp_before_healing?).ok()?,
            hp_after_cleanup:u32::try_from(view.hp_after_cleanup?).ok()?,all_enemies_escaped:combat.all_enemies_escaped()})
    }
}

/// M41: the label of the `PublicSearch` playout research stream (keyed by a branch's sample key; see
/// [`research_playout_pick`]).
pub const PUBLIC_PLAYOUT_LABEL:&[u8]=b"spire-gym-public-search-v1/playout\0";
/// M41: the fixed-length message of one playout pick key.
fn playout_message(playout_seed:u64,ordinal:u64)->Vec<u8>{
    let mut message=PUBLIC_PLAYOUT_LABEL.to_vec();message.extend_from_slice(&playout_seed.to_be_bytes());message.extend_from_slice(&ordinal.to_be_bytes());message
}
/// M41: the `PublicSearch` playout rule's uniform pick in `0..bound` (`bound >= 1`) for the branch whose sample key is
/// `origin`, at its `ordinal`-th accepted action, under `playout_seed`. The key is
/// `HMAC(origin, PUBLIC_PLAYOUT_LABEL || playout_seed_be || ordinal_be)` and the draw is the research stream's unbiased
/// sampler (as R1, R3 and the M40a identical pick), so the pick is deterministic, separate from every game stream and
/// from the other `origin`-keyed streams. Research only: the game never reads it.
pub fn research_playout_pick(origin:&[u8;32],playout_seed:u64,ordinal:u64,bound:usize)->usize{
    use crate::combat::belief::Uniform;
    debug_assert!(bound>0,"a playout pick needs a candidate");
    if bound<=1{return 0}
    let key=crate::combat::rng::hmac_sha256(origin,&playout_message(playout_seed,ordinal));
    crate::combat::belief::ResearchStream::new(key).below(bound as u128) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{rng::Partition, Outcome};
    use crate::content::{CardId, RelicId};

    fn start(hp:u32,relics:Vec<RelicId>)->StandardCombatStart{
        let deck=(1..=10).map(|instance|CardInstance{id:CardId::Bludgeon,instance,upgrades:1,misc:0}).collect();
        StandardCombatStart{character:Character::Ironclad,ascension:0,encounter:EncounterId::Cultist,burning:None,bottled_cards:vec![],position:None,
            resources:AuthoredRunStart{hp,max_hp:80,gold:7,deck,relics,potions:vec![None;3],relic_counters:Default::default()}}
    }

    /// Design §4.4: the combat scope stops at the combat's own terminal: no settlement, rewards, Run terminal or
    /// Run-level random draw; the combat-end hook (Burning Blood) has applied, the settlement relic has not.
    #[test]
    fn combat_scope_stops_at_the_combat_terminal(){
        for (relics,healed) in [(vec![RelicId::BurningBlood],6),(vec![RelicId::MeatOnTheBone],0)]{
            let mut run=Run::prepare_standard_combat(start(30,relics),RunRng::new([3;32],Partition::Test,0)).unwrap();
            let deck=run.state.deck.clone();
            run.enter_standard_combat().unwrap();
            assert!(run.enter_standard_combat().is_err(),"one entry per scope");
            let rng=run.state.rng.clone();
            while run.combat_scope_terminal().is_none(){
                let d=run.decision().unwrap();
                let play=d.candidates.iter().find(|c|matches!(c.action,GameAction::Combat(crate::combat::CombatAction::PlayCard{..}))).unwrap_or(&d.candidates[0]).action.clone();
                let t=run.step(&play).unwrap();
                assert_eq!((t.reward,t.terminal),(0,None));
            }
            let t=run.combat_scope_terminal().unwrap();
            assert_eq!((t.outcome,t.hp_after_cleanup,t.all_enemies_escaped),(Outcome::Victory,(t.hp_before_healing+healed).min(80),false));
            assert_eq!(run.state.rng,rng,"no Run RNG draw after entry");
            assert_eq!((run.state.combat_progress.settled,run.state.last_combat_checkpoint.is_none(),run.state.terminal,run.state.deck.clone()),(0,true,None,deck));
            assert!(run.state.combat.is_some()&&run.decision().unwrap().candidates.is_empty());
        }
    }

    /// Final review M7 (PM ruling): only profiles that publish public knowledge maintain it — the combat scope
    /// (`standard-combat-v1`) and Standard Runs; Gym66 and captured profiles never do.
    #[test]
    fn public_knowledge_is_maintained_only_where_published(){
        let rng=||RunRng::new([5;32],Partition::Test,0);
        let mut scope=Run::prepare_standard_combat(start(70,vec![]),rng()).unwrap();scope.enter_standard_combat().unwrap();
        assert!(scope.state.combat.as_ref().unwrap().maintains_public_knowledge());
        assert!(scope.state.combat.as_ref().unwrap().draw_knowledge().is_ok());
        let encounter=EncounterId::Cultist;
        let entry=CombatTrainingEntry{encounter,hp:80,max_hp:80,deck:TRAINING_CARDS.iter().take(10).map(|c|(*c,0)).collect(),relics:vec![],potions:vec![None;3],neows_lament_remaining:None};
        let mut gym66=Run::prepare_combat_training_v2_with_gold(entry,0,rng()).unwrap();gym66.enter_training_combat(encounter).unwrap();
        let combat=gym66.state.combat.as_ref().unwrap();
        assert!(!combat.maintains_public_knowledge());
        assert!(combat.draw_knowledge().is_err()&&combat.preroll_sets().is_empty(),"no knowledge, never stale");
        let mut standard=Run::new_room_scenario(RunConfig{character:Character::Silent,ascension:0},
            CreationProfile{neow_eligible:false,..CreationProfile::experienced()},rng(),super::rooms::RoomScenario::Standard).unwrap();
        let mut m10=Run::new_room_scenario(RunConfig{character:Character::Ironclad,ascension:0},
            CreationProfile{neow_eligible:false,..CreationProfile::experienced()},rng(),super::rooms::RoomScenario::M10IroncladHeart).unwrap();
        for (run,maintained) in [(&mut standard,true),(&mut m10,false)]{
            for _ in 0..200{
                if let Some(combat)=run.state.combat.as_ref(){assert_eq!(combat.maintains_public_knowledge(),maintained);break}
                let d=run.decision().unwrap();let action=d.candidates[0].action.clone();run.step(&action).unwrap();
            }
            assert!(run.state.combat.is_some(),"reached a combat");
        }
    }

    /// M34s-b b1 (design §4.6.3): the transplant is a positive list of combat inputs; Run-level hidden and progression
    /// state (Run RNG, map, room loop, pools, events, history, ledgers) is absent, so perturbing it changes nothing.
    #[test]
    fn transplant_holds_no_run_level_state(){
        let mut run=Run::new_room_scenario(RunConfig{character:Character::Silent,ascension:20},
            CreationProfile{neow_eligible:false,..CreationProfile::experienced()},RunRng::new([9;32],Partition::Test,0),super::rooms::RoomScenario::Standard).unwrap();
        for _ in 0..200{ if run.state.combat.is_some(){break} let a=run.decision().unwrap().candidates[0].action.clone();run.step(&a).unwrap(); }
        assert!(run.state.combat.is_some(),"reached a combat");
        let mut other=run.clone();
        other.state.rng=RunRng::new([77;32],Partition::Final,9);other.state.map=None;other.state.room_loop=None;
        other.state.history.rooms.clear();other.state.seen_bosses=Default::default();other.state.relic_pools=None;other.state.event_pools=None;
        other.state.card_rarity_offset=Some(-40);other.state.potion_offset=30;other.state.reward_ledger=Default::default();
        other.state.last_combat=None;other.next_choice=12_345;other.state.stored_note=(CardId::Strike,3);other.state.neow_eligible=true;
        let (a,b)=(run.combat_scope().unwrap(),other.combat_scope().unwrap());
        assert!(a==b,"Run-level state never enters the transplant");
        let s=&a.state;
        assert!(s.map.is_none()&&s.room_loop.is_none()&&s.relic_pools.is_none()&&s.event_pools.is_none()&&s.history==RunHistory::default());
        assert_eq!((s.rng.clone(),s.combat_scope.is_some(),a.next_choice),(RunRng::new([0;32],Partition::Test,0),true,0));
        assert!(s.combat.as_ref().unwrap().maintains_public_knowledge());
        // Outside a live combat, after a fault or at a Run terminal there is no transplant.
        let mut idle=Run::new(RunConfig{character:Character::Ironclad,ascension:0},CreationProfile::experienced(),RunRng::new([1;32],Partition::Test,0)).unwrap();
        assert_eq!(idle.combat_scope().err(),Some(RunError::InvalidAction));
        idle.install_terminal_for_test(RunTerminal::Death);
        assert_eq!(idle.combat_scope().err(),Some(RunError::Terminal));
    }

    #[test]
    fn combat_scope_rejects_impossible_starts(){
        let rng=||RunRng::new([3;32],Partition::Test,0);
        let mut s=start(30,vec![]);s.ascension=21;
        assert_eq!(Run::prepare_standard_combat(s,rng()).err(),Some(RunError::InvalidAscension(21)));
        let mut s=start(30,vec![]);s.burning=Some(BurningEliteBuff::Strength);
        assert!(Run::prepare_standard_combat(s.clone(),rng()).is_err(),"burning on a monster");
        s.encounter=EncounterId::GremlinNob;
        let mut run=Run::prepare_standard_combat(s,rng()).unwrap();run.enter_standard_combat().unwrap();
        assert!(run.combat_identity().unwrap().burning);
        // Ordinary Runs never enter the combat scope.
        let mut ordinary=Run::new(RunConfig{character:Character::Ironclad,ascension:0},CreationProfile::experienced(),rng()).unwrap();
        assert_eq!(ordinary.enter_standard_combat().err(),Some(RunError::InvalidAction));
        assert!(ordinary.combat_scope_terminal().is_none());
    }

    /// M41 T1: the playout pick is a function of (origin, playout seed, ordinal, bound) only, in range, and spread.
    #[test]
    fn research_playout_pick_is_deterministic_and_keyed(){
        let (o,p)=([1;32],[2;32]);
        for bound in [1usize,2,3,7,40]{for ordinal in 0..20{
            let x=research_playout_pick(&o,0,ordinal,bound);
            assert!(x<bound);assert_eq!(x,research_playout_pick(&o,0,ordinal,bound));
        }}
        assert_eq!(research_playout_pick(&o,9,3,1),0,"a single candidate needs no draw");
        let trace=|origin:&[u8;32],seed:u64|(0..64).map(|ordinal|research_playout_pick(origin,seed,ordinal,1_000_003)).collect::<Vec<_>>();
        assert_ne!(trace(&o,0),trace(&p,0),"the sample key matters");
        assert_ne!(trace(&o,0),trace(&o,1),"the playout seed matters");
        let t=trace(&o,0);assert!(t.windows(2).any(|w|w[0]!=w[1]),"the ordinal matters");
        let mut counts=[0usize;4];for ordinal in 0..4_000{counts[research_playout_pick(&o,5,ordinal,4)]+=1;}
        assert!(counts.iter().all(|c|(850..1150).contains(c)),"uniform over the pool: {counts:?}");
    }
    /// M41 T1: every label keyed by a branch's sample key (`origin`) is pairwise prefix-free, so the playout stream is
    /// disjoint from R1–R3 (M40c hidden-move rolls run on the R2 restream) and the M40a identical pick; and the playout
    /// label is also disjoint from the gameplay and research-root labels.
    #[test]
    fn origin_keyed_labels_are_prefix_free(){
        let labels:[&[u8];6]=[b"r1-draw-order",b"r2-run-root",b"r2-run-rng",b"r3-preroll\0",b"spire-gym-public-search-v1/identical-pick\0",PUBLIC_PLAYOUT_LABEL];
        for (i,a) in labels.iter().enumerate(){for (j,b) in labels.iter().enumerate(){if i!=j{assert!(!b.starts_with(a),"{:?} prefixes {:?}",String::from_utf8_lossy(a),String::from_utf8_lossy(b));}}}
        for other in [b"spire-lab-run-rng-v1\0".as_slice(),b"spire-lab/run-combat-stream/v1/",b"spire-lab/rng/v1/stream\0",RESEARCH_SAMPLE_LABEL,RESEARCH_START_LABEL]{
            assert!(!other.starts_with(PUBLIC_PLAYOUT_LABEL)&&!PUBLIC_PLAYOUT_LABEL.starts_with(other));
        }
        assert_eq!(playout_message(7,9).len(),PUBLIC_PLAYOUT_LABEL.len()+16,"fixed-length playout messages");
    }
    /// M41 (design-v2 §5.3): the early `None` for a combat without an outcome equals the full form at live, terminal
    /// and faulted combats.
    #[test]
    fn combat_scope_terminal_fast_path_equals_the_full_form(){
        fn full(run:&Run)->Option<CombatScopeTerminal>{
            run.state.combat_scope?;
            let combat=run.state.combat.as_ref()?;let view=combat.public_full().ok()?;
            Some(CombatScopeTerminal{outcome:view.outcome?,hp_before_healing:u32::try_from(view.hp_before_healing?).ok()?,
                hp_after_cleanup:u32::try_from(view.hp_after_cleanup?).ok()?,all_enemies_escaped:combat.all_enemies_escaped()})
        }
        for (hp,seed) in [(30u32,3u8),(80,4),(2,5)]{
            let mut run=Run::prepare_standard_combat(start(hp,vec![RelicId::BurningBlood]),RunRng::new([seed;32],Partition::Test,0)).unwrap();
            assert_eq!(run.combat_scope_terminal(),full(&run));
            run.enter_standard_combat().unwrap();
            let mut faulted=run.clone();faulted.state.fault=Some(RunFault{kind:RunFaultKind::Invariant("m41 test fault"),checkpoint:"m41.fault",committed_events:vec![]});
            assert_eq!(faulted.combat_scope_terminal(),full(&faulted));
            for _ in 0..400{
                assert_eq!(run.combat_scope_terminal(),full(&run));
                if run.combat_scope_terminal().is_some(){break}
                let d=run.decision().unwrap();
                let a=d.candidates.iter().find(|c|matches!(c.action,GameAction::Combat(crate::combat::CombatAction::PlayCard{..}))).unwrap_or(&d.candidates[0]).action.clone();
                run.step(&a).unwrap();
            }
            assert!(run.combat_scope_terminal().is_some(),"reached the terminal");
        }
    }
}
