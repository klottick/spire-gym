# Changelog

Changes from the versioned contract freeze onward. The earlier `## CHANGES`
entries are retained in [observation vocabulary history](docs/observation-vocabulary.md).

## Unreleased

No changes yet.

## 1.2.9 — effective at the commit tagged v1.2.9

See the [1.2.9 release notes](docs/releases/v1.2.9.md).

- Set the project and Python package version to `1.2.9`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys and fingerprints
  remain unchanged.
- Standard rules ID advances to `spire-gym-native-standard-rules-v10` for the gameplay fixes below. Standard
  `RunEpisodeRecord`s made under `spire-gym-native-standard-rules-v9` fail closed on replay; there is no
  multi-version support.
  - Fixed (spire-dww): a Standard creation profile that marks Bronze Automaton as seen now reaches the core's
    seen-boss history under the core's name. Before, the Automaton never counted as seen, so unseen-first selection
    treated it as unseen. An experienced profile (every boss seen) always got Bronze Automaton as its Act 2 boss, and
    with Champ and Bronze Automaton both seen the old code chose Bronze Automaton and skipped the unseen Collector. An
    unseen Champ still took precedence as before. With all three Act 2 bosses seen, the Act 2 boss is again the native
    seeded draw from Champ, Bronze Automaton and Collector. Act 1 and Act 3 selection is unchanged. The public creation vocabulary is unchanged:
    `seen_bosses` still names the boss `"BronzeAutomaton"` in the creation JSON, `info["creation"]`, the environment
    spec and records.
    - **Contract:** no schema, observation, descriptor or fingerprint change; Python API names are unchanged. All 24
      Standard and 12 legacy `FROZEN_REPLAY_DIGESTS` are unchanged.
    - **Legacy frozen profiles:** M9 Run-v1, M10 Heart Run-v2, M10 policy Run-v3, Gym66 `ironclad-combat-v1`/`-v2` and
      `combat-v1` do not build their boss history from a Standard creation profile and stay byte-identical; their rules
      IDs are unchanged.
    - **Re-pinned Heart routes:** seven of the eight supplied Heart routes now meet a different Act 2 boss. Steps,
      terminal and return are unchanged; only the observation digest moves (`Watcher-A0` is unchanged):
      - `Ironclad-A0` (`0xb0`, 326, 200): `68fa6aae39331b9a32558faa9cdf3f50a15f3edfa1d5c5349d1120ac3ad59c62` → `a6c6dc907420ea4397c79580ddefefddde725fd4512ec0ad0c1c754fa53baaab`
      - `Ironclad-A20` (`0xb8`, 345, 201): `ce7a144543a3d4415ac88905e6b0fe4f880b54281121088d30f580cfd4ae25e9` → `808705aa1bf233ce77de073b726e192222d383023d1d7b4e937040818fc03fd1`
      - `Silent-A0` (`0xb1`, 331, 200): `abd9bcf37c5353c119e76643d4441af689f84a2efd2dcb6d3d68e0691c89d966` → `1359b06d9b48956d0bbf066efa2e1f27a91e6d148378b1cd93d1102e003ebef1`
      - `Silent-A20` (`0xb9`, 333, 201): `c7018575a7a6f21a1cae2c2b929917e173747e35df61450174409d0298224835` → `baba8044ce1cd7a402fe9191d9ba07c3fda362c0858f5ce5b344f41d75e46965`
      - `Defect-A0` (`0xb2`, 309, 200): `aad1c50e18a855b1d93756a9086f15c775907fe3b835aa0cdb968ad50dccee7a` → `0cfa6bda509d8cbff02889a290e0e15995bdbe63a4f2a543cbfaef6630b6a467`
      - `Defect-A20` (`0xba`, 329, 201): `b79d9c6edc55ab0c9f61864e41e8e790242a9044cf0889b4914381bf3d1eb7c6` → `5d2631b176c940e48c0a13acdcd689e1fa9ecb9ef9ea0f5f22fc7518dee4ee38`
      - `Watcher-A20` (`0xbb`, 419, 201): `f3ec007c54cc65a4c4df75b0083ff84ca37a39d107c8cb693dd5a9eb47f5a75f` → `5651ed4ed78cccc3a086298d0f443ca1b3090bed69cb5fc16d82ea549244e201`
    - The two saved Corpse Explosion / Stasis Orb stress prefixes were recorded when every experienced Act 2 boss was
      Bronze Automaton. Their test now declares that history (Champ and Collector seen), which reproduces the same
      selection, so the saved actions replay unchanged.
  - Fixed (spire-k79): a full-runtime combat could issue only 999 card identities (the starting deck plus every card
    created since, never reused), so a legal long combat faulted with `issued_combat_cards` when it created its 1,000th
    card. The original assigns each card a random identity and has no such cap. The runtime bound is now 32,767
    (`issued_combat_cards`, limit 32,767), and ownership validation of full-runtime combats follows it. Allocating the
    next identity no longer rescans every issued identity.
    - **Unchanged limits:** the standalone `standard-combat-v1` entry still admits at most 999 identities for its
      supplied deck plus opening generation up to the first published decision. An opening that would issue the
      1,000th still faults with `issued_combat_cards` (limit 999), and the catalog still rejects such an entry with the
      same message. A card first created by a player step after that decision (for example Toolbox's pick) counts
      against the runtime bound. Legacy combats and scenarios, entry decks, positions, permanent decks and one
      generation request (`generated_card_request`) keep their 999 bounds. The separate `combat_card_identity`
      overflow is unchanged.
    - **What a long combat reaches next:** in the demonstrated Standard fixtures, the observation's `combat_cards` rows
      (1,024 in the dense layout and compact Bounds preset, 832 in compact Play) are reached first: a committed step
      that publishes more rows is the existing typed `Capacity` fault (dense) or the post-step delivery fault with the
      `Capacity` cause (compact). Other row, action or value limits can be reached first in other states.
    - **Rules IDs:** the change is in the shared combat engine, so M10 (Heart, policy and Gym66
      `ironclad-combat-v1`/`-v2`) advances to `spire-gym-native-m10-rules-v7` and M9 to `spire-gym-native-m9-rules-v8`;
      older M9/M10 records fail closed. Standard joins the `spire-gym-native-standard-rules-v10` bump above. `combat-v1`
      is exempt (it is not a full-runtime combat and cannot create cards). The diagnostic milestone IDs (M12–M25 and
      `spire-gym-native-m21-watcher-combat-rules-v1`), outside the frozen family, are unchanged, as at earlier
      shared-engine bumps.
    - **Contract:** no schema, observation, descriptor or fingerprint change; Python API names, all 24 Standard and 12
      legacy `FROZEN_REPLAY_DIGESTS`, the eight Heart pins above and `PublicRoot::digest()` values are unchanged (no
      frozen trajectory reaches 1,000 identities). Every combat that never issues 1,000 identities behaves exactly as
      before.
    - **Search memory estimates:** the per-Run retained-heap estimates rise to 832 KiB, twice the new measured peak
      of 408,113 non-knowledge bytes, rounded up to 64 KiB: compact search from 768 KiB, and dense search
      (`BRANCH_RUN_BYTES_ESTIMATE`) from 64 KiB, which was calibrated on ordinary decks and already did not cover a
      999-card root (390,366 bytes). The peak was measured, in both layouts, on states with 1,024 published rows, a Mask
      branch extended past a full-view `combat_cards` overflow (1,039 cards), and retained purged copies. `spec()`
      reports the larger `run_estimate`, `branch_retained_bytes_bound`, `retained_bytes` and `max_retained_bytes` values
      for dense search; no ID, fingerprint or digest changes. States outside the measured envelope, which Mask branches
      can reach, are not covered.

## 1.2.8 — effective at the commit tagged v1.2.8

See the [1.2.8 release notes](docs/releases/v1.2.8.md).

- Set the project and Python package version to `1.2.8`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Fixed (spire-i9n): Standard Run observations (dense and compact) now publish the full Act 1 map (`map_nodes`,
  `map_edges`), `context.map_boss` (`known = 1`), and `context.winged_moves` (`0 / known = 1`) at the floor-0 Neow
  screen and through every Neow follow-up screen before the first map move (card reward, potion reward, Neow deck
  selection, and relic obtain follow-ups), with `current_node` remaining `-1 / known = 0` until the first map move, as
  in the original game. See [Standard Run API](docs/standard-run-api.md#observation).
  - **RNG & gameplay invariance:** No RNG draw moved (`RunRng` keys Act 1 map and boss scopes independently of Neow).
    Every seed gives identical maps, bosses, Neow options/rewards, actions, rewards, and terminals; only Neow-screen and
    Neow follow-up observations gain the map and `map_boss`. In the test-only supplied Heart harness
    (`m36_heart::supplied_start`), the Act 1 map is now generated before `supply_hp_and_keys`, so the supplied Heart
    test starts keep the Act 1 burning elite just like public runs.
  - **Contract & compatibility (drop-in):** No rules-ID, schema, or fingerprint bump. All schema IDs, observation and
    combat-view fingerprints, Python API names, `PublicRoot::digest()` values, and `spire-gym-native-standard-rules-v9`
    remain unchanged. Existing Standard `RunEpisodeRecord`s remain replayable.
  - **Legacy frozen profiles:** M9 Run-v1, M10 Heart Run-v2, M10 policy Run-v3, Gym66 `ironclad-combat-v1`/`-v2`, and
    `combat-v1` stay byte-identical (all legacy identities, fingerprints, and replay digests unchanged).
  - **Re-pinned Standard digests:** All 24 Standard `FROZEN_REPLAY_DIGESTS` re-pinned with identical steps, terminal,
    and return (all 12 legacy digests unchanged):
    - `standard/Ironclad/A0` (`0x3601`, 65, `Death`, 3): `a967c7928bf7cc930a52fb3e1bae7ac0a0069832d5296680871109fa3838573f` → `2bdac7ba70429f5ab823195339e028540af2aec14cb987e0eb8e2396f64575f6`
    - `standard/Ironclad/A0` (`0x3602`, 56, `Death`, 1): `70ea64026eaa9d9a1f6d99bc8395ae06ecdb14342a5c9ded132b87d987eea7b1` → `2844390d88236d41a359e4d19d128af980d43004a02b51de02f664fbe1c5c6c7`
    - `standard/Ironclad/A10` (`0x3601`, 54, `Death`, 3): `ffeacaba5c25e8a807cacc28893527a2931be1fd61db631d69cd779d21126593` → `11312cf57af362ca3ebfa53fe0efe2041cb614c9358462390b7b33e2c1bfa438`
    - `standard/Ironclad/A10` (`0x3602`, 26, `Death`, 0): `5285684b1dcb9e7fd92a83eaea01f239ed06a0d69ce4c3b2cc3ddf755993d542` → `c8baea41f0b81a05ea6ca705a905306fd22b4fe6dad18e8a060b17ca868fcfbb`
    - `standard/Ironclad/A20` (`0x3601`, 54, `Death`, 3): `531a097d64a832f09170cc32b8b3c65d32a63755f01cca4b4737e5b05f6d2eb1` → `1ab09b3fa629aaa1afa611c3e6538950935cbd22ef1c3cf7dfaa046ce26410a0`
    - `standard/Ironclad/A20` (`0x3602`, 26, `Death`, 0): `cddedfaead5298f32c008c2e54d34f3a8dcbf109027de6f448322a8f51892b56` → `152120e40d4560b49a99bdeb1a3225e20437144d3a222fb94bfa65b05461850b`
    - `standard/Silent/A0` (`0x3601`, 95, `Death`, 4): `93a7500aefb526953a6ad93bca3dcdeee7f66d96e3a2b70ce13e4e75a01df8e0` → `de86bca91a6306e3bcd3e02899929166a924a34dbc2c9d63381b5f17b20e13fd`
    - `standard/Silent/A0` (`0x3602`, 59, `Death`, 1): `2d9bddfbb33171d5ee33f240e72a0b0ca16fc0d84b3d1c86fe433922dc51754c` → `544657945591dd4ef5966918a79e36e898d946691371b542c7547f892f298310`
    - `standard/Silent/A10` (`0x3601`, 45, `Death`, 2): `8b0514780e3a92a78fc23acb2bb55d729c7f408056ef0de0eda4025735ed86b4` → `4257a26ac6e3f083c53a114d0e34e5463091f0daf80560aaf66c6cc52cb1b8c9`
    - `standard/Silent/A10` (`0x3602`, 28, `Death`, 0): `02f9c4df8b3324ec5619d1dfdb945c8adcd2aafb8a2d2c9e7371c8c169cb8d09` → `3a50c17d90cd715a8b31c7ab2c89be8f5c95bd5bc6e683e4ba92c8826df89505`
    - `standard/Silent/A20` (`0x3601`, 41, `Death`, 2): `51c1b9cb8335f28f246cbde2d6c6199fb57a027d486574d321caa4024ef36741` → `8c4c558cefd0b1216ff3ab16db7cf9fed5edc6666ea0f011991dfee181547305`
    - `standard/Silent/A20` (`0x3602`, 28, `Death`, 0): `4dfbf10a60c9348a93a94db49adadddccb6bb32b01959bef70dbf4606fbc00e4` → `dd04dc20e739c520810b8d2696ed390ef4a2e22a512e1c31fe5667e4981c230c`
    - `standard/Defect/A0` (`0x3601`, 45, `Death`, 2): `114e85e0bf4a51b6648d30c6584def35325444edd8aa8e5826f22f000c5aaeeb` → `83f9c6a37cdbe36ad57b85e28647615f0760eca61d7c70ac725ecf237df6a47d`
    - `standard/Defect/A0` (`0x3602`, 86, `Death`, 6): `b6a5df4774aacb33e038114789cb17ea7db8b89945f1e85b54cb9e7fe7e9b172` → `71c5ea0ffa04a647bdb47558cc8c131658104dfddffcd1417a820aedba3c4d27`
    - `standard/Defect/A10` (`0x3601`, 61, `Death`, 3): `94a6ff98df770b51c995fa8efd30665211bfec9174e40e75590d80b4afdd1c2f` → `f69d4fd0af3619c27cbacd7572a098acb83038b831efe34a39776f29e6fb7611`
    - `standard/Defect/A10` (`0x3602`, 36, `Death`, 0): `594eb3f0c532b1b9e34a9c3711b7f9b7671da7e57b7fdebc1c297cf8a056143d` → `f3c2540127b9b49552d31b5551395b88df0f4d314b099250980a76f3a2aabafa`
    - `standard/Defect/A20` (`0x3601`, 45, `Death`, 2): `22c8f06c493521880c892999a6b8690167092c8875cc96edec3116ff0379d2b1` → `dbffefc900497ba1c4d6a03e2c318082cf2b6bf3fc7b6a198f6e611cb469e5c3`
    - `standard/Defect/A20` (`0x3602`, 28, `Death`, 0): `68b2cd2479653656df807397bc6a28eccf015f2476d36f5431d6f452c46ce5d6` → `5f32a7aa8268957bfe4a7541e78b3a1bf41cc2eb475b2e0e294e81d35b2d6516`
    - `standard/Watcher/A0` (`0x3601`, 41, `Death`, 2): `6dfa92cce8240c4fcec763aa108f3f2aa722a080af6c026c3b9755f2f2611f52` → `669da44c67cd8d77dee3e40c0f238b0dbae99083251b0d65a610b6c59e5932a3`
    - `standard/Watcher/A0` (`0x3602`, 26, `Death`, 0): `54a1f3766283c810f6e8c5cdee7a9bed26370304f573fded4b77cb1e60231e7b` → `e7b9eddd73fe4d4e2fbdb7be9336b6d83a81490923ecb9cc9997c9b5e239179f`
    - `standard/Watcher/A10` (`0x3601`, 11, `Death`, 0): `1d260ca5429d9028613d987e54a89660f9cb91b68c8e6835d6049b899650cdf1` → `024019433f221e010748e2458755e3d137303e469bb353bbbc88b5e64fb2878a`
    - `standard/Watcher/A10` (`0x3602`, 28, `Death`, 0): `6d7a2a51bd6a941a582130873fd68ec9c2472f7736a423895f71afdd5121d590` → `27a41085d011a749a7141b67df2fbb6437fd161f725f67f40152d39454c6cac1`
    - `standard/Watcher/A20` (`0x3601`, 11, `Death`, 0): `16962d7a0a65359d392c31dbd96f4a30f3cdefbdd59f6f7a439ff391ecda1d56` → `540ac42a0ca7a92cf04be5181f35196ba8c5b068ebc898a299b2e849524f1d09`
    - `standard/Watcher/A20` (`0x3602`, 26, `Death`, 0): `00d3987e09e629061a6b7b70a39f4543ea8f48166059ab859a5886b4a9c25573` → `1794265c10c556045bde4ecda7bfe43e977e77839782567003e59a9303efd94c`
  - **Re-pinned supplied Heart routes:** All 8 `HEART_PINS` re-pinned with identical steps, terminal (`HeartVictory`),
    and return:
    - `Ironclad-A0` (`0xb0`, 326, 200): `c638771eabf05bf5c395411db185b2223c1ebba59f2f9ee9559ecdebe01dc7e0` → `68fa6aae39331b9a32558faa9cdf3f50a15f3edfa1d5c5349d1120ac3ad59c62`
    - `Ironclad-A20` (`0xb8`, 345, 201): `3848afe5c093bd6325fc8d5a2adcd14a86e664ecf7a34139f7ab089106d8cb54` → `ce7a144543a3d4415ac88905e6b0fe4f880b54281121088d30f580cfd4ae25e9`
    - `Silent-A0` (`0xb1`, 331, 200): `3b13da0be4868081fa2e52452679a178d88265c4d3e964070d6de654bbb0768b` → `abd9bcf37c5353c119e76643d4441af689f84a2efd2dcb6d3d68e0691c89d966`
    - `Silent-A20` (`0xb9`, 333, 201): `f3832bb40dcfad7d69fd292fed6f897fd749035aee00bdd025cc8f791f276357` → `c7018575a7a6f21a1cae2c2b929917e173747e35df61450174409d0298224835`
    - `Defect-A0` (`0xb2`, 309, 200): `fc1ec03ace05fe2f277883a63c5db29f9704e5c52b8c091cbaa9b59925d555a9` → `aad1c50e18a855b1d93756a9086f15c775907fe3b835aa0cdb968ad50dccee7a`
    - `Defect-A20` (`0xba`, 329, 201): `bff68827117c57730e8f87cffb28cc386087efda640e6c1a2268831009c1beaf` → `b79d9c6edc55ab0c9f61864e41e8e790242a9044cf0889b4914381bf3d1eb7c6`
    - `Watcher-A0` (`0xb3`, 351, 200): `c9384539b9b37de731e9e186d81f51f45c7e89c56d0368b9b359c485ceb84518` → `3ef4f9ead86f648edab89fa97301e1d32804982649397b0eaff72dd8cc7cc4b9`
    - `Watcher-A20` (`0xbb`, 419, 201): `c0ee98db1a97ff06ad169e929c18aef83033991a0478e345acce178897954bab` → `f3ec007c54cc65a4c4df75b0083ff84ca37a39d107c8cb693dd5a9eb47f5a75f`
  - **Re-pinned M35 cross-layer agreement fixture (`crates/spire-env/tests/fixtures/m35_agreement_digests.json`):** All 8
    `corpora.r1` (Standard Run batch) digests re-pinned (`corpora.r4` `standard-combat-v1` digests unchanged):
    - `r1[0]`: `714a71571fd91326f10c93b66a5b0dfd14f158c10a052f57c5a602ad2b4338fd` → `150392b77a235759c923f74ff9c4abd29ae08f4c29a0481b0a009bd1da56d2f2`
    - `r1[1]`: `6cd20e80b695dc67d6bf92b6b2b22186db390f4d4fc7ad556a66fc5ea0d1b9e7` → `b6376a319f980e232ed494377fa4017bf97c4beaaf78273b89cdce7933e6297a`
    - `r1[2]`: `119d07196db23a8060b3d0ed21a977c02cbdca7698f6065e123c2d193bbf6e1b` → `40df112ebe7f8b95956a83524ca66c4439d2886f9876f8d1ef3ff400fa23c87b`
    - `r1[3]`: `ebe9783729a009bd57ee8068afc1db6c9cc63713dfe9c2370d0f1d6b49d87c9c` → `6f763edd3929c2cd3228bd1ec6a976788254d0fef937ae535b9f3f2346634081`
    - `r1[4]`: `047ef2e66a1f8b8f3aebba68970c8d7f32abdd9ad11ae74c77a1999a1e9aa249` → `ccb6df97d6a9ebc8658f26b5b219bd2b18f6ab73c16c4d2c91ab0592a473fe30`
    - `r1[5]`: `fd5e28aa27d4514211afebd5339512d64b02e25706712b90472ebddb6d743434` → `18a71877a610b2b2ca3c1b7451019d5df10e7531d38ff6f2dfe8a201bce6c1ce`
    - `r1[6]`: `c80692c97929647cb8211c37a318f54ea34ecbaca1f7086c7aeef40e8e05212d` → `b969beb0e54d40e0445f19ec2ae6007c45a958271a432845287a779f5f0e3c2d`
    - `r1[7]`: `ff0c2866c49387d33e58da53b7e4b9372f2a20688e6792c748350fcec55c5ada` → `f418161ae7ccf69486925745f5c7295a3f17fafd0bdf1a614476c67c1aefa4d6`

## 1.2.7 — effective at the commit tagged v1.2.7

See the [1.2.7 release notes](docs/releases/v1.2.7.md).

- Set the project and Python package version to `1.2.7`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Changed (spire-dtm): Standard Run observations (dense and compact) and Standard combat views (dense and compact) now
  publish player-visible persistent relic counters in the existing `relics.visible_counter` column (`known = 1` whenever
  owned) for all 18 persistent relics matching the `combat_entry_resources` `relic_counters` convention:
  `neows_lament`, `inserter`, `pen_nib`, `nunchaku`, `ink_bottle`, `happy_flower`, `incense_burner`, `sundial`, `girya`,
  `tiny_chest`, `omamori`, `matryoshka`, `wing_boots`, `circlet` (numeric; absent-key default `0`, `1` for `circlet`),
  plus `lizard_tail`, `maw_bank`, `nloths_hungry_face` (`0` unused/active, `1` used) and `ancient_tea_set` (`0` unarmed,
  `1` armed). Previously only `neows_lament` and `inserter` were published. `du_vu_doll` (derived from `permanent_cards`),
  combat-only counters and greyed states, and hidden internal latches remain unknown (`0 / known = 0`); see
  [Standard Run API](docs/standard-run-api.md#observation).
  - **Contract & compatibility (drop-in for epoch `gym-1.2.4`):** Observation values became known in an existing column
    with no layout, dtype, bound, vocabulary or gameplay change. All schema IDs, observation/combat-view fingerprints,
    `combat_entry_resources` fingerprint, Python API names and rules IDs (`spire-gym-native-standard-rules-v9`) remain
    unchanged. Existing Standard `RunEpisodeRecord`s remain replayable.
  - **Legacy frozen profiles:** M9 Run-v1, M10 Heart Run-v2, M10 policy Run-v3, Gym66 `ironclad-combat-v1`/`-v2` and
    `combat-v1` stay byte-identical (all legacy identities, fingerprints and replay digests unchanged).
  - **Public search:** `PublicRoot::digest()` changes for combat roots that own any of the 16 newly published relics
    (because the root digest hashes the Standard combat view); roots without those relics are unchanged. Because
    `PublicSearch` branch keys and `reachable_recipe` `sample_start` keys derive from `PublicRoot::digest()`, those
    roots draw different valid sampled worlds for the same research or reset seed, so cross-build comparisons on roots
    owning those relics will differ by design.
  - **Re-pinned Standard digests:** All 36 `FROZEN_REPLAY_DIGESTS` (24 Standard + 12 legacy) are unchanged (0/24 short
    Act-1 Standard episodes acquired one of the 16 newly published relics). Six of the eight supplied Standard
    `HEART_PINS` (75% of full-run Heart routes) re-pinned with identical steps, terminal (`HeartVictory`) and return
    (`Ironclad-A20` and `Silent-A0` unchanged):
    - `Ironclad-A0` (`0xb0`, 326, 200): `5f31c0cd66674f0f0fca44bf3fb3f176d056c00e2f86570b6d850a680a69e9b8` → `c638771eabf05bf5c395411db185b2223c1ebba59f2f9ee9559ecdebe01dc7e0`
    - `Silent-A20` (`0xb9`, 333, 201): `67ef446c929a18e7e30cfc6499f7126f5f54dc084df28de7d38f9f7af386096c` → `f3832bb40dcfad7d69fd292fed6f897fd749035aee00bdd025cc8f791f276357`
    - `Defect-A0` (`0xb2`, 309, 200): `70adf7fcf5394c2e26e449ae367a45d14b813050c7499c4ec75e69dbdf757a87` → `fc1ec03ace05fe2f277883a63c5db29f9704e5c52b8c091cbaa9b59925d555a9`
    - `Defect-A20` (`0xba`, 329, 201): `645ef434ffcff74f9944fb7737f8b7d991d31a6c161688b63f9963a54975ab00` → `bff68827117c57730e8f87cffb28cc386087efda640e6c1a2268831009c1beaf`
    - `Watcher-A0` (`0xb3`, 351, 200): `2eb747eaa4f2cf7c02134b5b574c429073f9e2c5ce586b823e3477af07c9102d` → `c9384539b9b37de731e9e186d81f51f45c7e89c56d0368b9b359c485ceb84518`
    - `Watcher-A20` (`0xbb`, 419, 201): `796349df66aeec0477a5941b77a882add4949bea7265fb364805770ee9296735` → `c0ee98db1a97ff06ad169e929c18aef83033991a0478e345acce178897954bab`

## 1.2.6 — effective at the commit tagged v1.2.6

See the [1.2.6 release notes](docs/releases/v1.2.6.md).

- Set the project and Python package version to `1.2.6`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Fixed (spire-3zm): Standard public search on a Runic Dome root could hand out redrawn worlds that the engine rejects.
  When an enemy drops to 0 HP during its own move under hidden intents, the search records a fixed public stand-in for
  that move. The stand-in was the species' first attack, whatever its position in the move cycle. For Spire Spear (killed
  during Skewer) and Spire Shield (killed during Smash), this produced a move history the game cannot reach. Any later
  branch step that stopped at a selection (an exhaust, discard or other hand choice), including inside `playout_many`,
  then faulted with the redacted core fault.
  - The stand-in is now the first attack that the species' move cycle allows after the public history. The cycles of
    Spire Shield, Spire Spear and Corrupt Heart now have one owner, shared with the engine's state validation.
  - Gameplay is unchanged: the records are never read by a rule. Rules IDs, replay digests, Heart pins, fingerprints
    and layouts are unchanged, and the search and belief contracts stay at `spire-gym-public-search-v1` and
    `spire-gym-public-belief-v1`.
  - The only roots whose digest or worlds change are Runic Dome roots after a Shield or Spear death at such a slot. Those
    roots previously faulted at their next selection.
- Additive (spire-3zm): the public root refusal reason "a redrawn hidden-move world is not a valid combat state"
  (`Unsupported::HiddenWorldInvalid`). It is a backstop that refuses a root whose redrawn enemy history the species'
  move selection could not produce, instead of faulting later; no supported content is known to reach it.
- Additive (spire-3zm): a redacted public-search core fault now carries its closed class.
  - The Rust error is `RunSessionError::SearchCoreFault(CoreFaultClass)`, replacing
    `DeliveryFault(BRANCH_CORE_FAULT)` for core faults and contained panics. `CoreFaultClass` has `kind` (one of
    `spire_core::run::CORE_FAULT_KINDS`) and the static `checkpoint`.
  - Python exposes it as `fault_class` on the scalar `RunFaultError` and on the `step_many` and `playout_many` fault
    dicts.
  - The message stays `search core fault (redacted)`, and the existing keys and the record form are unchanged.
  - Rust callers that matched `DeliveryFault(BRANCH_CORE_FAULT)` on these search results should match
    `SearchCoreFault(_)` instead, or use `RunRecordError::from_error`, which still returns the old record form. The
    Python surface is unchanged apart from the added `fault_class`.
  - Two test-only diagnostics hooks (`supply_player_power`, `supply_enemy_hp_and_block`) are added behind
    `m34-diagnostics`.

## 1.2.5 — effective at the commit tagged v1.2.5

See the [1.2.5 release notes](docs/releases/v1.2.5.md).

- Set the project and Python package version to `1.2.5`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Additive: tiered-verb native playout rule and resource summary fields (M42, spire-9wa).
  - Adds rule `tiered_verbs` (`PUBLIC_PLAYOUT_TIERED_RULE_ID = "spire-gym-public-playout-tiered-v1"`) next to
    `uniform_exclude_verbs` (`spire-gym-public-playout-v1`, unchanged and byte-identical). `PlayoutRule::tiered_verbs`
    picks uniformly among legal actions outside `never_verbs` and `last_resort_verbs`, else among `last_resort_verbs`,
    else among all legal actions; defaults are `DEFAULT_PLAYOUT_NEVER_VERBS` (`use_potion`, `discard_potion`) and
    `DEFAULT_PLAYOUT_LAST_RESORT_VERBS` (`end_turn`). Overlap between the two sets is rejected. Uses the same
    counter-keyed `research_playout_pick` stream as `uniform_exclude_verbs` (returning 0 without hashing when only one
    candidate is eligible, with no effect on later steps).
  - Extends `PlayoutSummary` with `player_gold: u32` and slot-indexed `potions: Vec<i32>` (Standard `potion` vocab ids,
    `0` for empty slots), and adds `PublicSearch::potion_capacity`, `PlayoutRule::{tiered_verbs, default_tiered, rule_id,
    never_verbs, last_resort_verbs}`. Documents and pins the engine invariant that for any terminal branch
    (`terminated == true`), `player_hp` equals `hp_after_cleanup`.
  - Python `NativePublicSearch` and `PublicSearch`/`PublicBranch` `playout_many`/`playout_action` accept additive
    optional keywords `never_verbs=None` and `last_resort_verbs=None` (mutually exclusive with `exclude_verbs`), and
    `PlayoutResult` adds `player_gold` (`uint32`), `potion_kind` (`int32`) and `potion_present` (`int8`).
  - Per-branch `permanent_cards` `misc`/upgrade deltas are deferred for a future additive extension once a consumer
    schema is specified. Existing names, defaults, rules ids, layouts, fingerprints, replay digests, Heart pins and root
    digests are unchanged, so no contract version bump is needed.

## 1.2.4 — effective at the commit tagged v1.2.4

See the [1.2.4 release notes](docs/releases/v1.2.4.md).

- Set the project and Python package version to `1.2.4`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Additive: native public-search playouts (M41, spire-n6b). `PublicSearch::playout_many` and
  `PublicSearch::playout_action` play branches under the declared public rule `spire-gym-public-playout-v1`: uniform
  over legal actions whose Standard verb is not excluded, default `end_turn` and `discard_potion`. Draws come from a new
  research stream keyed by the branch's sample, the playout seed and its step. The new Rust names are `PlayoutRule`,
  `PlayoutConfig`, `BranchPlayoutRequest`, `BranchPlayout`, `BranchPlayoutOutcome`, `PlayoutSummary`, `EnemyHp`,
  `PUBLIC_PLAYOUT_RULE_ID`, `DEFAULT_PLAYOUT_EXCLUDED_VERBS`, `REFUSAL_HIDDEN_ORDER_PICK`, `REFUSAL_NO_LEGAL_ACTION`,
  `STANDARD_PLAYOUT_VERBS` and `PublicSearch::enemy_capacity`, plus
  `spire_core::run::{research_playout_pick, PUBLIC_PLAYOUT_LABEL}`. The new Python names are
  `NativePublicSearch.playout_many`/`playout_action`, `PublicSearch.playout_many`, `PublicBranch.playout_action` and the
  `PlayoutResult` stub type. There is a new example, `examples/public_playout.py`. Existing names, defaults, rules ids,
  layouts, fingerprints, replay digests, Heart pins and root digests are unchanged, so no contract version bump is needed.
- Internal, no output change: `step` and `step_many` with the Mask view now share one transition function with
  playouts. `Run::combat_scope_terminal` skips building the public combat view while the combat has no outcome; the
  result is equal because that view's outcome is the combat's own outcome.
- Added a regression test for Fear No Evil (spire-in0). The card reads the target's intent before its hit resolves,
  and the hit resolves before entering Calm, matching the original game's order. Gameplay is unchanged.

## 1.2.3 — effective at the commit tagged v1.2.3

See the [1.2.3 release notes](docs/releases/v1.2.3.md).

- Set the project and Python package version to `1.2.3`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- Standard public search admits more exact draw states after retired repeat copies,
  public card-class changes and agreeing draw-pile positions. The existing
  search and replay contracts stay at their current versions.
- Standard public search supports Runic Dome roots (spire-61l stage 3). Each enemy's
  hidden move is redrawn from a public record of its roll inputs, so roots no longer
  refuse every hidden-intent decision. Card reads of a hidden intent, unidentifiable
  executed moves, shown pre-rolls and unclassified changes still refuse, with three
  new additive refusal reasons. Gameplay, observation, action, descriptor and root
  layouts, fingerprints and replay digests are unchanged, and roots without Runic
  Dome keep their digests. The search and belief contracts stay at their current
  versions.

## 1.2.2 — effective at the commit tagged v1.2.2

See the [1.2.2 release notes](docs/releases/v1.2.2.md).

- Set the project and Python package version to `1.2.2`. The version bump
  changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs. The `build_info()` keys, fingerprints
  and replay digests remain unchanged.
- spire-sjh extends typed engine diagnostics to reachable combat arithmetic,
  power, HP and Run resource limits. Cards with bounded calculations remain
  selectable when legal and report the fault on dispatch. FTL retains its
  Slow-scaled damage after it leaves the in-play slot. Self-Forming Clay
  accrues pending Block beyond 999, and Maw and Champ report typed limits on
  their turn counters. Rules IDs advance to Standard v9, M10/Gym66 v6 and M9 v7.

## 1.2.1 — effective at the commit tagged v1.2.1

See the [1.2.1 release notes](docs/releases/v1.2.1.md).

- Set the project and Python package version to `1.2.1`. The version bump
  leaves the `build_info()` keys, fingerprints and replay digests unchanged.
  It changes the build digests because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs.
- spire-sjh fixes Giant Head's Slow and energy gain in the shared combat
  engine. Slow counts completed card plays beyond 999, scales normal damage
  with the original binary32 calculation, and resets at round end. Legal
  gains at high energy succeed and cap live energy at 999.
- Native limit faults expose a value-only bound for Slow's signed 32-bit
  representation, the generated-card request size, the number of issued
  combat identities, and numeric combat identity exhaustion. Python exposes
  the bound on the existing RunFaultError and applicable scalar, batch and
  PublicSearch fault reports. See [engine bounds](docs/standard-run-api.md#engine-bounds).
  The follow-up spire-sjh work covers other reachable limits, including
  power and damage arithmetic, maximum HP and permanent Run resource limits.
- Rules IDs advance to `spire-gym-native-standard-rules-v8`,
  `spire-gym-native-m10-rules-v5` (including Gym66) and
  `spire-gym-native-m9-rules-v6`. Older rules IDs fail replay compatibility.
  Combat-v1 uses its separate legacy combat setup and cannot route through
  these full-runtime Slow, energy, or generation paths.

## 1.2.0 — effective at the commit tagged v1.2.0

See the [1.2.0 release notes](docs/releases/v1.2.0.md).

- Set the project and Python package version to `1.2.0`. The version is a value, not a
  frozen name: the bump leaves the `build_info()` keys, frozen identities, fingerprints and
  replay digests unchanged. `source_digest` changes, because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs.
- M39b adds the opt-in `spire-gym-standard-combat-view-compact-v1` layout
  for standalone Standard combat sessions and batches and PublicSearch branch
  views. `observation="compact"` selects `standard-combat-compact-v1`;
  pass `capacity_preset="standard-combat-compact-play-v1"` for smaller arrays.
  Both presets support capacity overrides and report typed overflow faults.
  Dense remains the default. See the [Standard combat API](docs/standard-run-api.md#compact-standard-combat-view-m39b).
- The `dev` dependency group adds pytest-xdist 3.8.0 (with execnet 2.1.2) so
  the full Python suite can run across workers; see
  [development](docs/development.md#full-python-suite-in-parallel). Because
  `pyproject.toml` is a build-digest input, extensions built after this change
  report new `source_digest` and `file_digest` values. Runtime behavior and
  frozen identities are unchanged.
- spire-lez: the `a20_checks` example adds `S.step_limit_episodes` to its JSON
  and prints a stderr line for each single-session episode that reaches the
  20,000-action limit, giving its character, ascension, seed and step count.
  Diagnostic only; the episodes and other output are unchanged.
- M40a (spire-61l stage 1) admits more `PublicRoot` and branch cases; no gameplay,
  observation, action or descriptor layout, rules ID or frozen pin changes. A nested
  card play or queued repeat whose enemy target is the player's own choice (a repeat
  from Double Tap, Duplication, Burst, Amplify, Echo Form or Necronomicon of a hand
  play) is now a supported root; it was refused as "a nested card play holds an enemy
  target". Randomly targeted autoplay (Havoc, Mayhem, Distilled Chaos, Omniscience)
  and its repeats stay refused. A branch step that picks among identical unpublished
  draw-pile copies of a single-pick grid (Secret Weapon, Secret Technique, Omniscience,
  Seek) now removes a copy chosen by a label-free research draw instead of refusing with
  `HIDDEN_ORDER_PICK`, where the draw knowledge is exact for the class; two-pick Seek+,
  Frozen Eye, non-exchangeable copies and mixed published copies keep the refusal. See
  [standard-run-api](docs/standard-run-api.md) and [M34s](docs/milestones/m34s-search-scenario.md).
- M39a (spire-e0l) adds `spire_env::combat_entry_resources_descriptor()` and
  Python `spire_lab.combat_entry_resources.load()` / `_native.combat_entry_resources()`.
  The [versioned descriptor](docs/combat-entry-resources.md) publishes relic and
  potion admission, counter and companion rules, potion-slot counts and bounds
  for owned Standard combat entries.
- Standard combat catalog decoding and validation name known fields or
  resource classes in input errors, including `gold`, `hp`, `max_hp`, `deck`,
  `deck.upgrades`, `deck.misc`, `relics`, `relic_counters`, `potions` and
  `burning`. Catalog admission and error classes are unchanged.
- spire-d4h fixes copy and top-card autoplay order in the shared combat queue.
  On-use copies go ahead of previously queued cards. Havoc, Mayhem and Distilled
  Chaos append their revealed cards in order. A copied Havoc plays before the
  cards it and its original reveal. During a Distilled Chaos burst, an already
  queued potion card can therefore be Time Warp's twelfth play, and remaining
  queued cards retire unused. This can change selection boundaries, when Havoc
  rolls its next random target, and downstream gameplay.
- When multiple copy sources fire on the same use, their dispatch order reverses
  their enqueue order. Player powers enqueue in list order, then Necronomicon
  enqueues its copy, which plays first. This corrects M27 F9's dispatch order.
  Ordinary work such as Storm's Lightning resolves before those copies,
  correcting the dispatch-order assertion in the M16 Heatsinks regression.
- A card now completes its ordinary cleanup before the next queued card plays.
  A Havoc copy can reshuffle the finished original when the deck runs out.
  A card played by Havoc can also draw the original from discard. During a
  selection, the finished producer appears in its destination zone. A finished
  Blood for Blood in discard can receive its cost reduction when damage from
  playing a copy reaches the player.
- Two ordering limits remain. Omniscience appends both plays in the original,
  while the engine front-inserts each play and schedules the second after an
  eligibility check. Storm queues its channel ahead of Power cleanup in the
  original, and the engine can run the Power's finish checkpoint first.
  See [Delivery §7](docs/delivery.md#7-known-limits-by-surface).
- Rules IDs move to `spire-gym-native-standard-rules-v7`,
  `spire-gym-native-m10-rules-v4` (also Gym66) and
  `spire-gym-native-m9-rules-v5` under the shared-engine freeze. Earlier rules
  IDs fail closed. Observation, action and descriptor layouts are unchanged.
  The Watcher A0 supplied Heart digest changes because Omniscience now
  exhausts before the card it plays. Five boundaries report the corrected
  exhaust order. The route keeps its actions, rewards and HeartVictory.
  The other Heart pins, frozen replay digests, agreement digests and
  descriptor fingerprints match their existing values. Combat-v1 has no rules ID and its
  replay digest also matches.

## 1.1.1 — effective at the commit tagged v1.1.1

See the [1.1.1 release notes](docs/releases/v1.1.1.md).

- Set the project and Python package version to `1.1.1`. The version is a value, not a
  frozen name: the bump leaves the `build_info()` keys, frozen identities, fingerprints and
  replay digests unchanged. `source_digest` changes, because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs.
- spire-d8g fixes in the shared engine, found by the 2026-11-16 stress campaign. Rules IDs move to
  `spire-gym-native-standard-rules-v6`, `spire-gym-native-m10-rules-v3` (also Gym66) and
  `spire-gym-native-m9-rules-v4`; the engine is shared, so every frozen profile is treated as
  affected. Records with the old IDs fail closed. No observation, action or descriptor layout
  changes; fingerprints are unchanged.
  - A Smoke Bomb escape runs the victory effects, as the original does: its escape ends through
    the end-of-battle routine, which runs Meat on the Bone and then the player's victory callbacks.
    Burning Blood heals 6, Black Blood 12, Meat on the Bone 12 at or below half HP, Face of Cleric
    grants 1 Max HP, and Self Repair heals (it already did). Rewards stay suppressed.
    **Disclosure:** the M27 rule "G9: victory relics do not fire on Escaped" was wrong; its tests
    (`m27_smoke_bomb_rules_and_settlement`, `m27_g9_escape_skips_victory_relics`, now
    `m27_g9_escape_runs_victory_relics`, `m27_meat_on_the_bone_boundary` and
    `m27_face_of_cleric_boundary`) are amended. The diagnostics combat validator already
    expected the heal and faulted (`Invariant("victory healing")`).
  - Meat on the Bone checks its half-HP threshold on the HP before the victory heals (Burning or
    Black Blood, Self Repair) and before Face of Cleric's Max HP, as the original runs it first.
    An Ironclad winning at 40/80 now ends at 58 (it ended at 46). Only the threshold input changes.
  - A card's base cost no longer depends on a target. It used to come from a target-validated
    payload, so with no enemy targetable (Awakened One's rebirth window) Infernal Blade faulted
    (`Unsupported("Infernal Blade generated attack cost unavailable")`). A differential over every
    card kind at upgrades 0 and 1 (Searing Blow at every level), each character's combat, and
    every base-cost read in the workspace and diagnostics test suites shows no value change
    wherever the old derivation priced a card.
  - Every effect that reads a card's cost now sees it in a no-target window, as the original does,
    where costs are static card fields. Such a window has no targetable enemy, for example a won
    combat's final boundary or Awakened One's rebirth. Observations show the cost there (the
    displayed `effective_cost` is known instead of unknown; the layout does not change), and the
    cost-reading effects act on it: Snecko Eye and Confusion, Snecko Oil, Mummified Hand,
    Forethought, Madness, Enlightenment, Bullet Time, Setup, Establishment, Sands of Time,
    Nightmare, Recycle, Liquid Memories, the end-of-turn reset of temporary costs, and the cost
    rebase on an in-combat upgrade (Apotheosis, Armaments+). The cost also orders same-card copies
    in a draw-pile choice grid opened in such a window. Draw-pile knowledge views of Watcher's
    Evaluate, Wish and Reach Heaven also now show their cost, with targetable enemies too; that is
    observation only. **Release note:** in no-target windows these cost-reading
    effects can now behave differently from v1.1.0, matching the original. A Confusion roll on a
    drawn card, for example, now changes its cost and advances the card RNG. The displayed cost is
    the only cause of the re-pins: the Heart pins Ironclad-A20, Silent-A0, Silent-A20 and
    Watcher-A20, whose steps, terminal and return are unchanged, and six of the eight M35 R4
    `standard-combat-v1` agreement digests (`tests/fixtures/m35_agreement_digests.json`; R1 is
    unchanged). With the old cost derivation swapped back in, every one of them reproduces its old
    pin. The frozen replay digests and the combat-v1 digest are unchanged.
  - Time Warp's 12th card can be one Distilled Chaos played, directly or through a card it played:
    a Double Tap, Burst, Echo Form, Amplify or Necronomicon copy, or Havoc's top card. The burst's
    other queued cards are retired unused, enemies gain 2 Strength and the turn ends once queued
    work drains, as with card-owned autoplay. It used to fault
    (`Invariant("Time Warp card decision continuation absent")`). The card order for a copy of
    Havoc and for Havoc under Distilled Chaos still differs from the original and is tracked as
    spire-d4h; those cases now complete under the Time Warp rule instead of faulting.
  - A cancelled queued card (Time Warp's early end: Distilled Chaos, Havoc, Mayhem, Omniscience,
    repeats) is retired through the played-card cleanup, as the original's use-card cleanup does:
    a Power leaves the piles instead of going to the discard or exhaust pile, and Strange Spoon
    rolls for an exhaust card. A queued card that cannot be used (for example Havoc's top card
    under Normality, or a Status or Curse) is retired the same way.
  - Exemption, an input-timing interleave that is not modelled: in the original, Distilled Chaos
    used while Time Warp's 12th card is still queued leaves top-card actions that survive the
    early end. Potions are offered only at decision boundaries here, so this order cannot occur
    (see [delivery](docs/delivery.md#7-known-limits-by-surface)).
  - The Heart's Invincible caps the final damage of a hit. The Boot, which raises an unblocked
    1–4 to 5, now applies before the cap, as in the original. It used to apply after the cap and
    overspend Invincible below 0, and the validator then faulted ("Invincible is Heart-owned and
    bounded by its A0 allowance"). The other defender caps keep their original order: a monster's
    Intangible applies before The Boot, and the player's Intangible applies first. Changes only a
    hit against the Heart with The Boot.
  - Diagnostics only (default-off `m34-diagnostics`): `run::diagnostics::supply_gold`, the stress
    harness's gold supply, used by the E5 replay test. No other API change.
  - Omamori can negate a transformed curse. An event transform (Living Wall "Change", Drug Dealer,
    Transmogrifier) removes the chosen card and obtains the output through the negation-capable
    owner that Neow and Astrolabe already use: a transformed curse spends an
    Omamori charge and is not added, and the chosen card stays removed. It used to fault
    (`Unsupported("a negated card obtain needs an *_or_negated owner")`). Only that previously
    faulting case changes.
  - An enemy dies once. As in the original's `die()` guard (`isDying`) and Poison's
    `currentHealth > 0` check, a Death callback for an enemy whose death already ran does
    nothing. A poison tick's completion no longer kills again an enemy that another hit killed
    first (Corpse Explosion's THORNS damage, for example). A Bronze Orb holding a Stasis card
    used to receive two Death hooks and fault (`Invariant("Stasis return death/custody")`); its
    card now returns once, to hand or to discard at 10 cards. The guard is global, and a census
    shows where it fires. In the whole workspace test run, the M28 traversal at A0–A20 (756 runs,
    uniform, reach and supplied) and the native fuzz smoke, it fired only in the two
    previously faulting Stasis replays and in its own unit test. The fuzz smoke summary hash and
    every frozen pin are unchanged.
  - Tomb of Lord Red Mask's 222 gold with Ectoplasm is blocked entirely, as the original's
    `gainGold` returns before changing gold; nothing else changes. The event's result check now
    expects the gain the shared gold owner actually makes. It used to fault
    (`Invariant("accepted Act3 event mutation frontier changed")`). Only that previously faulting
    case changes.
  - A queued repeat waits while an earlier card of the same parent has a selection open. In the
    original the action queue (the selection) drains before the card queue, so the choice resolves
    and then the copy plays, and it may open its own choice: Burst's copy of Survivor plays after
    Survivor's discard choice and then opens its own. Burst's copy of Havoc while Havoc's top card
    (Survivor) is choosing a discard, and Duplication Potion's copy of Havoc while Havoc's top card
    (Secret Technique) is choosing a Skill, used to fault at the selection boundary
    (`Invariant("Burst repeat child/parent ownership")`,
    `Invariant("Duplication repeat retains its actual card and captured child")`); they now run
    to completion. One ownership rule now covers the repeats of Burst, Echo Form, Amplify,
    Necronomicon and Duplication Potion (Double Tap's has no separate check). It is a validator
    change only: play order is unchanged, so only the previously faulting boundaries change. In
    those Havoc paths the order still differs from the original, which plays the copy of Havoc
    before Havoc's top card, so that choice is not yet open when the copy plays. This known
    difference is tracked as spire-d4h.
  - Nightmare's delivery can wait behind a start-of-turn selection. Foresight's Scry and Nightmare
    run in the same pre-draw power pass, in power-list order, both before the turn draw. With
    Foresight first, its Scry boundary used to fault
    (`Invariant("Nightmare template identity, owner, reset state, or delivery cursor invalid")`).
    The engine already ran them in list order. This is a validator change only.
  - The hand never exceeds 10 cards at end of turn. As in the original, retained cards are restored
    before the end-of-turn exhaust listeners' bottom-queued work runs: Dead Branch's card, Dark
    Embrace's draw and Feel No Pain's Block. That work therefore sees the restored hand and the
    10-card cap, so a card that does not fit goes to discard and a draw stops at 10. The work used
    to run first, and the restore could make an 11-card hand that faulted at the next draw
    (`Invariant("hand exceeds cap")`). A census of where the new ordering applies covered the
    workspace tests, the core diagnostics, the M28 traversal at A0–A20 (756 runs) and the native
    fuzz smoke. It applied in the two E10 tests (draw and card work) and in one Standard
    random-episode test, where the only work moved was Feel No Pain's Block, which now lands after
    the restore and still before the monster turn. It never applied in the traversal or the smoke.
    The smoke summary hash and every frozen pin are unchanged.
  - Documented limit (DELIVERY §7, "Maximum HP and counters"): relic and power counters such as
    Self-Forming Clay's pending Block are bounded at 999, like a Run's maximum HP. Past that the
    engine stops with a typed `Unsupported` fault, whereas the original has no cap. No engine
    change.

## 1.1.0 — effective at the commit tagged v1.1.0

See the [1.1.0 release notes](docs/releases/v1.1.0.md).

- Set the project and Python package version to `1.1.0`. The version is a value, not a
  frozen name: the bump leaves the `build_info()` keys, frozen identities, fingerprints and
  replay digests unchanged. `source_digest` changes, because `Cargo.toml`, `Cargo.lock` and
  `pyproject.toml` are digest inputs.
- Add M37a profiling diagnostics: the ignored `m37_phase_timing` test in
  `spire-env`, `examples/run_vector_phase_timing.py`, [profiling](docs/profiling.md) and
  a README Speed section. These are diagnostics and documentation only. No gameplay,
  identity, fingerprint, observation or API change.
- M37b internal performance work, with no contract change. Gameplay, RNG use, IDs, rules
  IDs, fingerprints, observations, masks, records and replay bytes are unchanged; the
  freeze tests, frozen replay, traversal and fuzz hashes match v1.0.0. See
  [performance](docs/performance.md) and [profiling](docs/profiling.md) for the numbers.
  - Card preparation clones the combat state once per legal-action enumeration, not once
    per (card, target) payload.
  - `RunSession` returns each observation by move and keeps no copy. `decision()`
    re-encodes it from the unchanged Run, so the bytes are identical.
  - The session step no longer re-enumerates legal actions to check an action it has
    just published.
  - Record headers reuse a per-session observation-spec fingerprint.
  - The Python batch binding stacks observations per slot on the batch's own workers,
    with the GIL released. Each call still returns new arrays.
  - Two internal, `#[doc(hidden)]` additive Rust methods support this: `Run::step_offered`
    and `SessionBatch::map_jobs`. They are not part of the documented API and add no
    Python names.
- Add M38a scaling diagnostics: the ignored `m38_component_scaling` test, `M37_CAPACITIES`,
  `M37_STACK=parallel|parallel-reuse` and `M37_EARLY_DROP` in `m37_phase_timing`, the
  `--loops` and `--drop-before-step` options and a release timer in
  `examples/run_vector_phase_timing.py`, and a
  [parallel scaling](docs/profiling.md#m38a-parallel-scaling) report. These are test and
  example diagnostics only. No engine, binding, gameplay, identity, fingerprint, observation
  or API change.
- M38b internal performance work, with no contract change. Gameplay, RNG use, IDs, rules
  IDs, fingerprints, observations, masks, records, replay bytes and the bytes, dtypes and
  shapes of every returned array are unchanged; the freeze tests, frozen replay, traversal and
  fuzz hashes match M38a, and a packaging differential compares the Python batch outputs with
  the previous binding call by call. See [performance](docs/performance.md) and
  [profiling](docs/profiling.md#after-m38b) for the numbers.
  - A Standard `NativeRunBatch.step` encodes each slot's observation straight into its rows
    of the returned stacked arrays on the batch's workers, instead of encoding per-slot rows
    and copying them. Fault rows, isolated slots and other profiles are filled as before.
  - The batch keeps a bounded pool of observation array buffers. When NumPy releases a
    returned `obs` array, its memory goes back to the pool and the next step reuses it, so a
    batch may hold up to two calls' observation memory between calls. Each call still
    returns new arrays that share no memory with any array still alive; `close()` empties the
    pool. Arrays released later, after `close()` or after the batch object is freed, still
    return to it within the same bound, and the pool is freed only when the last array from
    that batch has been released. The owner object behind those arrays (`a.base.base`) is now an internal
    `PooledColumn` instead of rust-numpy's `PySliceContainer`.
  - Run and combat-training batches give each worker a home range of slots, so a slot normally
    stays on the same worker thread between calls; idle workers then take unclaimed slots from
    other ranges ([batching](docs/batching.md#slots-seeds-and-workers)).
  - The Standard encoder looks vocabulary identities up in tables built once, builds its
    group layout once per capacities and worker thread, and pre-sizes card rows; Run RNG
    draws feed their HMAC input without building a message buffer (same bytes).
  - Two internal, `#[doc(hidden)]` additive Rust items support this:
    `spire_env::ObservationTarget` and `SessionBatch::step_into`. They are not part of the
    documented API and add no Python names.
  - The `a20_checks` example gains `--speed-check`, and `examples/speed_check.py` is new: short
    fixed diagnostic runs with JSON output for build records. They have no thresholds.
  - [Batching](docs/batching.md#slots-seeds-and-workers) now advises native callers to copy
    what they need and drop the previous rows before the next step.

- M38e: an opt-in compact Standard Run observation. Additive; the dense
  `spire-gym-standard-run-observation-v1` (`bf8e1d11…`), every default, frozen
  identity, replay digest and Heart pin are unchanged. See
  [Standard Run API](docs/standard-run-api.md#compact-observation-m38e).
  - New schema `spire-gym-standard-run-observation-compact-v1` with its own
    fingerprint domain, capacity preset `standard-compact-v1` and fingerprint
    `633b9424be5070a2890b01725949447badba919c5c8c5bd798922f8c2d2a2b2d` at that
    preset; added to the freeze identity table. Same groups, columns and
    semantics as dense; fewer rows and `int16`/`int32` values (136,842 bytes per
    slot of arrays instead of 763,720). Its descriptor's `semantics.capacity_preset`
    is `standard-compact-v1` and it adds two `semantics` keys, `layout` and
    `dense_schema`; a compact session's `environment_spec()` reports
    `capacity_preset` `standard-compact-v1` (or `custom`).
  - Python: keyword `observation="dense"|"compact"` (default `"dense"`) on
    `NativeRunSession`, `NativeRunBatch`, `RunEnv` and `RunVectorEnv`; methods
    `fault_cause()` (sessions, `RunEnv`) and `fault_cause(slot)` (batches,
    `RunVectorEnv`). The `run.py` `Observation` alias gains `int32` and `int16`
    arrays. No new module-level names.
  - Rust (`spire-env`): `RunObservationLayout`, `RunSession::new_standard_with_layout`,
    `RunSession::observation_layout`, `RunSession::fault_cause`,
    `RunCapacities::standard_compact`, `standard_compact_run_observation_spec`,
    `RUN_OBSERVATION_STANDARD_COMPACT_SCHEMA_ID`, `STANDARD_COMPACT_CAPACITY_PRESET_ID`,
    `record_observation_layout` and `encode_run_standard_decision_with_layout`;
    `RunRecordError::from_error` is now public. Internal, `#[doc(hidden)]`:
    `ObservationChunk` and `ObservationTarget::typed`.
  - A compact state that does not fit is a typed `Capacity` fault through the
    existing paths: a row overflow names the row group; a value outside its dtype
    names `"<group>.<column>"` with the dtype maximum as `capacity`. The record
    codec accepts such value-fault groups only in compact records.
  - `fault_cause()` exists for every layout and profile; it is `None` unless the
    session froze. Python redacts a core cause as other Python errors do.
  - Dense speed: native dense is unchanged within noise; the dense Python batch
    step is about 3–5% slower than after M38b (cause diffuse, likely the
    encoder's code generation; see [profiling](docs/profiling.md#after-m38e)).
  - Diagnostics: `M37_LAYOUT` and `M37_STACK=slab` in `m37_phase_timing`,
    `--observation` in `a20_checks`, `examples/run_vector_phase_timing.py` and
    `examples/speed_check.py`.
- spire-3xq combat fixes in the shared engine, found by the M38e capacity stress. Rules IDs
  move to `spire-gym-native-standard-rules-v4`, `spire-gym-native-m10-rules-v2` (also Gym66)
  and `spire-gym-native-m9-rules-v3`; the engine is shared, so every frozen profile is
  treated as affected. Records with the old IDs fail closed. Each fix changes only a path
  that used to fault, so the frozen replay digests, the combat-v1 digest and the Heart pins
  are unchanged. No observation, action or descriptor layout changes.
  - Berserk stacked to 5 or more grants its whole amount at the start of each turn, as the
    original does. The energy check used to reject gains above 4.
  - A queued Fire Breathing hit keeps the amount it was queued with, as the original's
    damage snapshot does. It used to fault when another Fire Breathing stacked first (for
    example through Mayhem).
  - A won combat opens no player choice. Reptomancer's cleanup queues its victory behind
    work already queued, so a Gambling Chip discard or a killing card's follow-up choice
    (Dagger Throw's discard) used to open with no living enemy and fault. One deviation
    remains: if a Wish choice came up in that window, the original could still pay Wish's
    gold when its screen opened before the battle ended (frame timing); the engine offers no
    choice there and is not known to reach that window.
  - A choice opened between a finished card and its queued repeat is accepted: Melange's
    Scry (after a reshuffle) resolves first, then Necronomicon's repeat plays, as in the
    original. It used to fault.
  - Reaching the 999 card identities a combat can issue is the typed `Unsupported` fault
    "generated card count/runtime boundary" on every generation path. Card creation through
    the CreateCard and CopyCard paths (for example enemy status cards or Mark of Pain's Wound)
    used to report it as `Invariant`. See [delivery](docs/delivery.md#7-known-limits-by-surface).
  - A step that stops at an inconsistent choice is a retained `Invariant` fault. It used
    to surface later as `InvalidAction` for an action the mask had offered.
- Correct the `standard-default-v1` capacity note: `offers` is bounded by purchases, not by
  the engine. With The Courier a shop keeps bought rows and appends a restock per purchase,
  so more than 512 rows needs at least 498 purchases in one visit. It fails closed with a
  typed `Capacity` fault ([Standard Run API](docs/standard-run-api.md)). No identity change.
- spire-0kr fixes in the shared shop and reward owners. The Standard rules ID moves to
  `spire-gym-native-standard-rules-v5`; records with v4 fail closed. M9, M10 (and Gym66) and
  the other legacy profiles are exempt: these paths need Complete item admission, which only
  the Standard Run and default-off diagnostics use. The m27 diagnostic Act 4 shop
  (`complete_act4_run`) also restocks in place now; it has no rules ID. Combat-v1 has no shop.
  No observation, action or descriptor layout changes; fingerprints are unchanged.
  - With The Courier, a bought card, relic or potion is restocked in its own row, as in the
    original's 13 fixed item slots. The restock takes a new choice ID at the bought row's
    index. The shop no longer keeps the bought row as `claimed` and appends the restock.
    Restock identities, prices and RNG draws are unchanged. After a Courier purchase, only
    the row order differs: the restock sits at the bought row's index, not at the end, and so
    do the later shop action candidates. The row count also differs. A shop now has at most
    15 rows, and `offers` needs at most 20 (the Library's card board). This replaces the
    Courier capacity note above. Without The Courier, a bought row stays `claimed` as before.
  - Circlet, the relic offered when the relic pools are exhausted, is priced from the
    original's Special-tier base of 400 in a shop, before the usual jitter and discounts.
    Shop entry and a Courier relic restock used to fault (`InvalidAction`) there. Only paths
    that used to fault change.
  - A Circlet reward row while Circlet is already owned stacks Circlet's counter, as the
    original does. The reward chooser (chests, combat and event rewards, Dig, Calling Bell)
    used to reject it with `InvalidAction`, although the mask offered it. Only that
    previously faulting choice changes.

## 1.0.0 — effective at the merge of PR #103

See the [1.0.0 release notes](docs/releases/v1.0.0.md).

- Freeze the documented Standard, card metadata, `build_info()`, batching,
  Python facade and selected legacy consumer contracts. Add native identity and
  semantic replay pins, Heart pins and Python public-name checks.
- Bound `PublicSearch` worker counts to `1..=256`; reject invalid values with
  `search workers must be 1..=256`. Use weak per-count pool handles and a single
  strong hot pool; a live search holds its selected pool until it drops or `with_workers`
  changes its count, reversing
  M35 P13's per-count residency.
- Fix the M34b diagnostics-only (`m34-diagnostics`) supplied-wound hook so its
  scripted hit cannot kill a target. This is test-only and does not change gameplay or a rules ID.
- Add the supplied from-start Heart acceptance for all four characters at A0
  and A20, plus the ignored A0–A20 supplied sweep.
- Add `a20_checks`, `run_vector_rollout.py`, `standard_combat_vector.py`, and a
  `standard_rollout --policy random|first_legal` option; add example and vector
  fault coverage. Isolate the readiness test's mocked CPU probe so it passes
  with the GPU hidden or visible. Repair the `test_build_metadata.py` probe
  crate, broken since M35 made `build.rs` digest the workspace through
  `src/identity.rs` (test-only).
- Retire Rust examples `m22_same_choices.rs`, `m23_same_choices.rs`, and
  `m24_same_choices.rs`; they depended on stale private receipts. The M21
  example remains historical support.
- Set the project and Python package version to `1.0.0`.
- Publish M36 contract, delivery, performance, profile and release documentation.
