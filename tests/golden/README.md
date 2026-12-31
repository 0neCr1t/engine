# Singles golden corpus

The exact output of the CLI for a fixed set of singles states. It shows whether a
change alters the singles cases listed in `cases.tsv`, and how. It covers
`generate-instructions`, `calculate-damage` and `expectiminimax -d 2`, which are
deterministic; MCTS and iterative deepening are left out.

| Path | Content |
| --- | --- |
| `cases.tsv` | One row per case: feature, case, state, subcommand and its arguments |
| `states/<feature>/` | State texts |
| `expected/<feature>/` | Expected output of each case |

The first corpus was generated with commit `f7b147f`. The cases of gen5 to gen8
were added later, with the engine of commit `3123c11`.

## Check a change

Run from the root of the repository, in a POSIX shell on Linux or in Git Bash on
Windows. The second and third arguments are a build directory, which can be
reused, and a new output directory; use absolute paths outside the repository.

```bash
SCRATCH="$(mktemp -d)"
tests/golden/run_golden.sh . "$SCRATCH/golden-target" "$SCRATCH/golden-actual"
tests/golden/compare.sh "$SCRATCH/golden-actual"
```

`compare.sh` exits with 0 when nothing differs, and prints the difference
otherwise. Add `doubles` as a fourth argument to `run_golden.sh` to check that a
binary with doubles gives the same output; `gen1`, `gen2` and `gen3` are always
built without it.

`make golden` does both checks inside `target/`. CI runs them for every pull
request, as [build-and-validation.md](../../.agents/build-and-validation.md#ci)
describes.

## Update the corpus

When a change alters singles on purpose, write the new output over the expected
one, with the same `SCRATCH`, and commit it with the change:

```bash
tests/golden/run_golden.sh . "$SCRATCH/golden-target" tests/golden/expected
git diff --stat tests/golden/expected
```

Check that every difference follows from the change, and explain it in the pull
request. Resolve a merge conflict in `expected/` by running these commands on the
merged code, never by hand.

To add a state, write it in `states/<feature>/`, add its rows to `cases.tsv` and
generate its output with the engine as it was before the change to protect
against. The first argument of `run_golden.sh` is the repository to build, so it
can be another worktree.

## Origin of the states

Each state comes from the tests named next to it.

### gen9

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `protosynthesis_sun_switch` | `test_protosynthesis_on_switchin_with_sun_up` |
| `quarkdrive_electric_terrain` | `test_quarkdrive_stays_up_but_consumes_boosterenergy_when_electricterrain_ends` |
| `trickroom_decrement` | `test_trickroom_decrements` |
| `hazards_magicguard_switch` | `test_magicguard_switching_into_all_hazards` |
| `auroraveil_snow` | `test_using_auroraveil_in_snow_sets_turns_and_decrements_end_of_turn` |
| `batonpass_sub_boosts` | `test_switching_from_batonpass_with_sub`, `test_batonpass_with_boosts` |
| `faster_uturn_pivot` | `test_faster_uturn_with_opponent_move` |
| `wish_futuresight_status` | `test_wish_healing_end_of_turn`, `test_futuresight_activating` |
| `ruin_weaknesspolicy_reflect` | `test_sword_of_ruin`, `test_weaknesspolicy` |
| `choiceband_mortalspin_tailwind` | `test_choiceband_locking`, `test_mortalspin_poison_and_remove_hazards` |

### terastallization

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `tera_activate_matchup` | `test_terastallizing` |
| `tera_stellar_contrary` | `test_tera_blast_stellar_with_contrary_increases_offensive_stats` |
| `tera_adaptability_stab` | `test_adaptability_with_tera_stab_is_225_percent` |
| `tera_prismarmor_defensive` | `test_prismarmor_respects_tera_type` |

### champions

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `mega_venusaur_basic` | `test_basic_mega_evolving` |
| `mega_absol_z_typechange` | `test_mega_evolving_into_alternate_forme_changes_types` |
| `mega_manectric_intimidate` | `test_mega_evolving_with_ability_activate` |
| `mega_venusaur_pursuit_switch` | `test_mega_evolving_using_pursuit_into_switch` |
| `unseenfist_protect` | `test_unseenfist` |
| `knockoff_champions_megastone` | `test_cannot_knockoff_champions_mega_stone` |

### bss

From `tests/test_bss_mechanics.rs`.

| State | Tests |
| --- | --- |
| `team_preview_abilities` | `test_team_preview_with_abilities_active_in_order` |
| `team_preview_basic` | `test_bss_generate_team_preview_instructions` |

### gen4

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `simple_double_boost` | `test_simple_in_gen4_doubles_effective_boost` |
| `wish_target_maxhp` | `test_wish_in_gen4_uses_target_pkmn_maxhp` |
| `sleep_one_turn_wakeup` | `test_gen4_one_turn_asleep_trying_to_wake_up` |
| `wonderguard_willowisp` | `test_wonderguard_1_hp_against_willowisp` |
| `glare_electric_sand` | `test_gen4_glare_into_electric_type` |
| `pursuit_switch_hazards` | `test_pursuit_into_switch_has_residuals_trigger_properly` |

### gen5

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `drizzle_sleep_switch` | `test_drizzle`, `test_gen5_switchout_while_sleep_resets_sleep_turns` |
| `flyinggem_acrobatics_taunt` | `test_flyinggem_and_acrobatics_together_gen5`, `test_fast_taunt_gets_applied_and_duration_increments` |
| `skilllink_substitute_rockyhelmet` | `test_skilllink_always_has_5_hits`, `test_triple_multihit_move_versus_substitute_and_rockyhelmet` |
| `ghost_steel_voltswitch` | `test_gen5_or_earlier_ghost_versus_steel`, `test_faster_uturn_with_opponent_move` |

### gen6

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `mega_manectric_voltswitch` | `test_mega_evolving_with_ability_activate`, `test_defiant_against_intimidate` |
| `pixilate_spikyshield` | `test_pixilate_gen6`, `test_using_spikyshield_against_contact_move` |
| `prankster_dark_destinybond` | `test_prankster_into_dark_type_earlier_gens`, `test_earlier_gen_nothing_happens_if_destinybond_is_used_while_already_having_destinybond`, `test_drought` |
| `souldew_futuresight_grassyterrain` | `test_earlier_gen_souldew_50_percent_boost_on_any_special_move`, `test_futuresight_activating`, `test_knockoff_boosts_damage_but_cannot_remove_if_stickyhold` |

### gen7

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `mega_scizor_pursuit_uturn` | `test_mega_evolving_using_pursuit_into_switch`, `test_slower_uturn_with_opponent_move` |
| `psychicterrain_priority` | `test_priority_move_on_grounded_pkmn_in_psychicterrain`, `test_priority_move_on_non_grounded_pkmn_in_psychicterrain`, `test_electricsurge` |
| `prankster_dark_destinybond` | `test_prankster_into_dark_type`, `test_later_gen_destinybond_cannot_be_used_twice_in_a_row`, `test_drought` |
| `disguise_rapidspin_hail` | `test_mimikyu_with_disguise_formechange_on_damaging_move`, `test_gen7_rapidspin_does_not_boost_speed` |

### gen8

From `tests/test_battle_mechanics.rs`.

| State | Tests |
| --- | --- |
| `wickedblow_banefulbunker_knockoff` | `test_wickedblow_gen8`, `test_banefulbunker_poisons`, `test_knockoff_removing_item` |
| `grassyglide_sandspit` | `test_grassyglide_in_grassyterrain_increased_priority`, `test_sandspit` |
| `snowwarning_healingwish_iceface` | `test_pre_gen9_snowwarning`, `test_healing_wish_does_not_consume_on_healthy_pkmn`, `test_iceface_eiscuenoice_switching_into_hail` |
| `risingvoltage_protean_webs` | `test_rising_voltage_requires_active_electric_terrain_and_grounded_target`, `test_gen6_gen7_gen8_protean_does_activate_when_already_typechanged`, `test_transistor_higher_boost_before_gen8` |

### gen1

From `tests/test_gen1.rs`.

| State | Tests |
| --- | --- |
| `speed_tie_burn_residuals` | `test_same_speed_branch_with_residuals_for_both_sides` |
| `swordsdance_burn_reflect` | `test_gen1_swordsdance_while_burned_sets_burn_nullify_volatile`, `test_reflect_halves_physical_damage_as_volatile` |
| `toxic_switch_hyperbeam` | `test_toxic_turns_into_poison_when_switching`, `test_hyperbeam_sets_mustrecharge` |

### gen2

From `tests/test_gen2.rs`.

| State | Tests |
| --- | --- |
| `roll_kill_crit_branch` | `test_branch_when_a_roll_can_kill` |
| `mintberry_rest_leftovers` | `test_mintberry_cures_rest` |
| `bellydrum_trapped_switch` | `test_bellydrum_with_negative_prior_boost`, `test_switching_out_while_other_side_is_partiallytrapped` |

### gen3

From `tests/test_gen3.rs`.

| State | Tests |
| --- | --- |
| `sand_ko_before_leftovers` | `test_end_of_turn_sand_kos_before_leftovers` |
| `taunt_disabled_chestoberry` | `test_taunt_re_enables_disabled_moves_when_being_removed`, `test_chestoberry_activates_when_using_rest` |
| `intimidate_clearbody_protect` | `test_intimidate_blocked_by_clearbody`, `test_regular_move_with_protect_side_condition` |
