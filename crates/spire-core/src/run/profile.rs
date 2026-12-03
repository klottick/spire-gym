use crate::content::{CardId, Character, EncounterId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunConfig { pub character: Character, pub ascension: u8 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreationProfile {
    pub neow_eligible: bool,
    pub seen_bosses: [Vec<&'static str>; 3],
    pub stored_note: (CardId, u32),
    pub fully_unlocked: bool,
    pub act4_enabled: bool,
}
impl CreationProfile {
    pub fn experienced() -> Self { Self {
        neow_eligible: true,
        seen_bosses: [vec!["Guardian", "Hexaghost", "SlimeBoss"], vec!["Champ", "Automaton", "Collector"], vec!["AwakenedOne", "DonuAndDeca", "TimeEater"]],
        stored_note: (CardId::IronWave, 0), fully_unlocked: true, act4_enabled: true,
    }}
}

/// Standard's encounter-to-history mapping: the simulator history name a boss carries in `seen_bosses` (Bronze
/// Automaton is "Automaton"). Standard creation profiles, Standard unseen-first boss selection and boss-fight discovery
/// use it; legacy selectors and diagnostic presets spell the same names directly.
pub fn seen_boss_name(id: EncounterId) -> Option<&'static str> {
    Some(match id {
        EncounterId::Guardian => "Guardian", EncounterId::Hexaghost => "Hexaghost", EncounterId::SlimeBoss => "SlimeBoss",
        EncounterId::Champ => "Champ", EncounterId::BronzeAutomaton => "Automaton", EncounterId::Collector => "Collector",
        EncounterId::AwakenedOne => "AwakenedOne", EncounterId::TimeEater => "TimeEater", EncounterId::DonuAndDeca => "DonuAndDeca",
        _ => return None,
    })
}
