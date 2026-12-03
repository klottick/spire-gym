//! Default-off fixed diagnostic initialization and read-only checkpoints. No arbitrary state importer.
#[cfg(feature="m27-diagnostics")]
pub(crate) mod m15_supplied_act4;
#[cfg(any(test,feature="m20-diagnostics"))]
mod m20;
#[cfg(any(test,feature="m20-diagnostics"))]
pub use m20::{M20DiagnosticLoadout,m20_supplied_act4};

#[cfg(any(test,feature="m22-diagnostics"))]
mod m22;
#[cfg(any(test,feature="m22-diagnostics"))]
pub use m22::{M22Diagnostic,M22DiagnosticBoss,M22DiagnosticBranch,m22_diagnostic,m22_supplied_boss,m22_diagnostic_checkpoint,M22DiagnosticCheckpoint,M22TransitionCheckpoint,M22CombatCheckpoint,M22DiagnosticCard,M22DiagnosticZone,M22CreationCheckpoint};

#[cfg(any(test,feature="m23-diagnostics"))]
mod m23;
#[cfg(any(test,feature="m23-diagnostics"))]
pub use m23::{M23DiagnosticBoss,M23PlayedFixture,M23Diagnostic,m23_supplied_boss,m23_played_fixture,m23_diagnostic};

#[cfg(any(test,feature="m24-diagnostics"))]
mod m24;
#[cfg(any(test,feature="m24-diagnostics"))]
pub use m24::{M24DiagnosticBoss,M24PlayedFixture,M24Diagnostic,m24_supplied_traversal,m24_supplied_boss,m24_supplied_boss_at,m24_played_fixture,m24_diagnostic,LOADOUT_V2_DECK,LOADOUT_V2_RELICS,LOADOUT_V2_POTIONS,LOADOUT_V2_HP};

#[cfg(any(test,feature="m25-diagnostics"))]
mod m25;
#[cfg(any(test,feature="m25-diagnostics"))]
pub use m25::{M25DiagnosticBoss,M25DiagnosticLoadout,M25PlayedFixture,M25Diagnostic,m25_supplied_traversal,m25_supplied_act4,m25_played_fixture,m25_diagnostic};

#[cfg(any(test,feature="m26-diagnostics"))]
mod m26;
#[cfg(any(test,feature="m26-diagnostics"))]
pub use m26::{complete_run,complete_combat};

#[cfg(feature="m27-diagnostics")]
mod m27;
#[cfg(feature="m27-diagnostics")]
pub use m27::{complete_act4_run,m27_capture_run,m27_pair_combat,m27_m14_supplied_run,m27_m15_supplied_run,CompleteItemSupply,M27RunCapture};
#[cfg(feature="m28-diagnostics")]
mod m28;
#[cfg(feature="m28-diagnostics")]
pub use m28::{standard_run, standard_shop_run, standard_event_run, standard_supplied_run, ShopSupply};
#[cfg(feature="m29-diagnostics")]
mod m29;
#[cfg(feature="m29-diagnostics")]
pub use m29::{standard_run_at, standard_supplied_run_at, standard_map_at};
#[cfg(feature="m34-diagnostics")]
mod m34;
#[cfg(feature="m34-diagnostics")]
pub use m34::{clear_map_burning_elite, combat_card_census, standard_supplied_run_with, supply_enemy_hp_and_block, supply_gold, supply_hp_and_keys, supply_player_power, supplied_combat, supplied_fault, supplied_wound_enemies};

#[cfg(feature="fuzz-diagnostics")]
mod fuzz;
#[cfg(feature="fuzz-diagnostics")]
pub use fuzz::fuzz_validate;
