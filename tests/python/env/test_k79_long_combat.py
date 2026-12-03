"""spire-k79: standalone Standard combats past the old 999-identity cap, through the Python facade (public rows,
typed cause, commit and freeze only)."""

import pytest

from spire_lab import _native
from spire_lab.gymnasium import StandardCombatEnv

from .test_standard_combat import catalog, legal_action

BOUNDS = "standard-combat-compact-v1"


def card(name, generated=False):
    return {"card": name, "generated": True} if generated else {"card": name, "upgrades": 0, "misc": 0}


def transmutation(energy):
    """998 Strikes plus Transmutation, Transmutation alone in hand at `energy`: the play adds exactly `energy` cards."""
    return {
        "id": f"k79-transmutation-{energy}",
        "character": "ironclad",
        "ascension": 0,
        "encounter": "jaw_worm",
        "hp": 999,
        "max_hp": 999,
        "gold": 0,
        "deck": [card("strike")] * 998 + [card("transmutation")],
        "relics": [],
        "potions": [None, None, None],
        "position": {"player": {"energy": energy}, "piles": {"hand": [card("transmutation")], "draw": [card("strike")] * 998}},
    }


def rows(obs):
    return int((obs["combat_cards_occupied"] != 0).sum())


def test_dense_publishes_1000_identities():
    with StandardCombatEnv(catalog(transmutation(1)), partition="test") as env:
        obs, _ = env.reset(seed=7)
        assert rows(obs) == 999
        obs, reward, terminated, truncated, _ = env.step(legal_action(obs, env.observation_spec(), "play_card"))
        assert (reward, terminated, truncated) == (0, False, False)
        assert rows(obs) == 1000


def test_compact_bounds_overflow_is_a_typed_committed_capacity_fault():
    with StandardCombatEnv(catalog(transmutation(26)), partition="test", observation="compact", capacity_preset=BOUNDS) as env:
        obs, _ = env.reset(seed=7)
        assert rows(obs) == 999
        action = legal_action(obs, env.observation_spec(), "play_card")
        with pytest.raises(_native.RunFaultError, match="post-step combat encoding failed"):
            env.step(action)
        cause = env.fault_cause()
        assert cause["capacity"] == {"group": "combat_cards", "required": 1025, "capacity": 1024}
        with pytest.raises(_native.RunFaultError):
            env.step(action)
