# Pokémon Showdown sources

Which Pokémon Showdown code each function or test follows. Paths and line numbers
are from commit `7aa073f`. Entries marked *Smogon calc* are the damage calculator
code a test compares against; where both disagree the engine follows Showdown, as
[the damage chain](doubles.md#damage-chain) explains.

[The mechanics matrix](doubles.md#mechanics-matrix) has the main source, status and
tests of each mechanic; this list adds the exact lines behind a specific function.
Add or update a row when you write a test or a branch whose expected value comes
from Showdown.

Tables copied from Showdown data are distributed under its MIT license, in
[data/showdown-license.txt](../data/showdown-license.txt).

## src/choices.rs

| Function | Sources |
| --- | --- |
| `aims_at_opponent` | `target` of each move in `data/moves.ts` |
| `MOVES`, Glaive Rush exposure | `data/moves.ts:6653-6684` |
| `apply_gen1_to_gen3_modifiers` | The move data of `data/mods/gen1/moves.ts`, `data/mods/gen2/moves.ts` and `data/mods/gen3/moves.ts`, with what they inherit from later generations |
| `add_charge_turn_boost` | `data/moves.ts:16629-16654`, `data/mods/gen1/moves.ts:726-737` |
| `MOVES`, `protect` of Roar and Whirlwind | `data/mods/gen5/moves.ts:722-726,985-989`, `data/moves.ts:15162-15176,20767-20781` |
| `apply_substitute_bypass` | `flags.bypasssub` of each move in `data/moves.ts`, `data/mods/gen4/moves.ts`, `data/mods/gen5/moves.ts` and `data/mods/champions/moves.ts` |

## src/gen2/generate_instructions.rs and src/gen3/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `before_move` | `data/mods/gen2/scripts.ts:199-203`, `data/mods/gen3/scripts.ts:391-401`, `data/mods/gen4/moves.ts:1040-1056`, `sim/battle.ts:1324-1332` |
| `handle_both_moves`, `State::prepare_end_of_turn` | `sim/battle.ts:2557-2566,2656-2667,2918-2928,3019-3028,3081-3095`, `sim/battle-actions.ts:107-115` |

## src/gen2/generate_instructions.rs, src/gen3/generate_instructions.rs and src/genx/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `generate_instructions_from_damage`, drain | `sim/battle.ts:2197-2208,2306`, `data/moves.ts:3503-3513`, `data/abilities.ts:2404-2411` |
| `generate_instructions_from_move`, Sleep Talk without a move to call | `data/moves.ts:16883-16900`, `data/mods/gen2/moves.ts:650-663`, `data/mods/gen3/moves.ts:559-578` |
| `confusion_before_move` | `data/conditions.ts:179-196`, `data/mods/gen6/conditions.ts:19-37`, `data/mods/gen4/conditions.ts:65-86`, `data/mods/gen2/conditions.ts:116-156`, `sim/battle-actions.ts:1908-1920` |

## src/gen2/choice_effects.rs, src/gen3/choice_effects.rs and src/genx/choice_effects.rs

| Function | Sources |
| --- | --- |
| `choice_special_effect`, Pain Split | `data/moves.ts:13142-13149`, `sim/pokemon.ts:1677-1689` |

## src/gen2/choice_effects.rs

| Function | Sources |
| --- | --- |
| `choice_special_effect`, Belly Drum | `data/mods/gen2/moves.ts:19-49`, `data/mods/gen2/scripts.ts:10-87` |

## src/gen1/generate_instructions.rs, src/gen2/generate_instructions.rs, src/gen3/generate_instructions.rs and src/genx/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `generate_instructions_from_move_pair` | `sim/battle.ts:443-472`, `sim/battle-queue.ts:424-428` |

## src/gen1/damage_calc.rs

| Function | Sources |
| --- | --- |
| `calculate_damage` | `data/mods/gen1/moves.ts:561-565,716-720,898-902`, `data/mods/gen1/scripts.ts:775-787,859-913`, `data/moves.ts:18472-18474` |

## src/gen1/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `add_after_action_instructions` | `data/mods/gen1/scripts.ts:163-166,193-196,285-294`, `data/mods/gen1/conditions.ts:12-29,108-129`, `data/mods/gen1/moves.ts:436-464`, `data/mods/gen2/conditions.ts:94-115,232-245`, `sim/battle-actions.ts:198-200` |
| `cannot_use_move`, `generate_instructions_from_move` after a knockout | `sim/battle.ts:2652-2655` |
| `end_of_turn_triggered` | `sim/battle.ts:2652-2655,2922` |
| `chance_to_wake_up` | `data/mods/gen1/conditions.ts:62-82` |
| `start_partial_trap`, `repeat_partial_trap`, `PARTIAL_TRAP_END_CHANCES` | `data/mods/gen1/conditions.ts:191-274`, `data/mods/gen1/scripts.ts:203-212,712-716,794-797` |
| `traps_without_damage` | `data/mods/gen1/scripts.ts:789-792` |
| `end_broken_partial_trap` | `sim/battle.ts:1675-1697,2629` |
| `recharging_move` | `data/mods/gen1/moves.ts:69-81,937-942`, `sim/side.ts:1187-1194` |
| `forced_move_index` | `sim/side.ts:683-700` |
| `PP_AFTER_UNDERFLOW` | `data/mods/gen1/scripts.ts:28-51` |
| `generate_instructions_from_existing_status_conditions` | `data/mods/gen1/conditions.ts:37-50,145-164`, `sim/battle.ts:2254-2280` |
| `immune_to_status` | `data/mods/gen1/moves.ts:835-895`, `data/mods/gen1/scripts.ts:574-576,719` |
| `generate_instructions_from_move`, recharge when the foe faints first | `sim/battle.ts:2652-2655`, `data/mods/gen1/conditions.ts:169-171,275-287` |
| `get_boost_amount` | `data/mods/gen1/scripts.ts:65-133` |
| `check_move_hit_or_miss` | `data/mods/gen1/scripts.ts:417-463` |
| `generate_instructions_from_damage` when a Substitute breaks | `data/mods/gen1/moves.ts:803-897`, `data/mods/gen1/scripts.ts:492-515,711-716` |
| `record_used_move`, `keeps_last_damage`, `is_counterable`, `counter_damage`, `set_last_damage` | `data/mods/gen1/moves.ts:146-228`, `data/mods/gen1/scripts.ts:7-11,279,352,464-465`, `sim/battle.ts:2163-2201` |
| `self_destruct` | `data/mods/gen1/scripts.ts:398-410,509-515` |
| `get_instructions_from_volatile_statuses`, confusion through a Substitute | `data/mods/gen1/moves.ts:874-884` |

## src/gen1/state.rs

| Function | Sources |
| --- | --- |
| `Pokemon::volatile_status_can_be_applied` | `data/mods/gen1/moves.ts:835-847`, `data/moves.ts:10218` |
| `State::set_conditional_mechanics` | `sim/side.ts:288-289` |
| `Side::immobilized_by_partial_trap`, `State::partial_trap_lock` | `data/mods/gen1/conditions.ts:191-216,242-268`, `sim/pokemon.ts:1104-1123`, `sim/side.ts:683-709` |

## src/gen1/choice_effects.rs

| Function | Sources |
| --- | --- |
| `choice_special_effect` for Bind, Clamp, Fire Spin and Wrap | `data/mods/gen1/moves.ts:69-81,115-128,315-328,930-943` |
| `choice_before_move`, Explosion against a Substitute | `data/mods/gen1/scripts.ts:509-515` |

## src/gen2/damage_calc.rs

| Function | Sources |
| --- | --- |
| `calculate_damage` | `data/mods/gen2/scripts.ts:10-67,586-600,636-661` |
| `confusion_self_hit_damage` | `data/mods/gen2/conditions.ts:130-155`, `data/mods/gen2/scripts.ts:10-67,636-663` |

## src/gen2/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `generate_instructions_from_move`, Roar and Whirlwind | `data/mods/gen2/moves.ts:600-609,817-826` |
| `generate_instructions_from_move`, critical-hit stages | `data/mods/gen2/scripts.ts:538-546`, `data/mods/gen2/moves.ts:5-9,105-112,239-245,293-296,544-552,642-646` |
| `get_boost_amount` | `data/mods/gen2/scripts.ts:68-87` |
| `check_move_hit_or_miss` | `data/mods/gen2/scripts.ts:141-143,210-251` |
| `add_after_action_instructions` | `data/mods/gen2/scripts.ts:114-119,139`, `data/mods/gen2/conditions.ts:2-15,80-115,232-257`, `data/mods/gen2/moves.ts:297-317`, `sim/battle-actions.ts:198-200` |
| `add_end_of_turn_instructions` | `data/mods/gen2/conditions.ts:157-164,197-214`, `data/mods/gen2/moves.ts:474-480`, `data/mods/gen2/items.ts:104-108`, `sim/battle.ts:408-427,480-491,2869-2875` |
| `cannot_use_move` after a knockout | `sim/battle.ts:2656-2662` |
| `cancel_pivot_after_fainting` | `sim/battle.ts:2656-2662`, `sim/battle-actions.ts:89-96,130-132` |
| `generate_instructions_from_switch` | `sim/pokemon.ts:1267-1288,1548-1552,2070-2080`, `data/mods/gen4/conditions.ts:102-105` |
| `generate_instructions_from_move`, recharge while the foe is replaced | `data/conditions.ts:364-378`, `sim/battle.ts:2656-2662,3019-3028` |
| `move_has_no_effect`, `run_move`, `apply_boost_instruction` and recoil against a Substitute | `data/mods/gen2/moves.ts:684-749`, `data/mods/gen2/scripts.ts:321-330` |
| `reflected_damage` | `data/mods/gen2/moves.ts:86-104,371-389`, `data/mods/gen2/scripts.ts:291` |

## src/gen2/state.rs

| Function | Sources |
| --- | --- |
| `Side::trapped` | `data/moves.ts:11511-11513,17483-17485`, `data/conditions.ts:208-221` |
| `Side::calculate_modified_stat` | `data/mods/gen2/scripts.ts:10-67` |

## src/gen1/state.rs and src/gen2/state.rs

| Function | Sources |
| --- | --- |
| `active_is_charging_move` | `data/conditions.ts:287-323`, `data/mods/gen1/conditions.ts:305-317`, `sim/pokemon.ts:1105-1108` |
| `multiply_boost` | `data/mods/gen1/scripts.ts:121-132`, `data/mods/gen2/scripts.ts:14-44` |

## src/gen3/abilities.rs

| Function | Sources |
| --- | --- |
| `ability_modify_attack_against`, Flame Body, Poison Point and Static | `data/mods/gen3/abilities.ts:53-62,173-182,222-231` |
| `ability_modify_attack_against`, Lightning Rod and Dry Skin | `data/mods/gen3/abilities.ts:125-135`, `data/mods/gen4/abilities.ts:269-273`, `data/abilities.ts:1098-1125` |
| `ability_modify_attack_being_used`, Guts and Stench | `data/abilities.ts:1771-1782`, `data/mods/gen3/scripts.ts:58-61`, `data/mods/gen4/abilities.ts:473-478` |

## src/gen3/choice_effects.rs

| Function | Sources |
| --- | --- |
| `modify_choice`, Blizzard, Growth and Toxic | `data/mods/gen3/moves.ts:103-106`, `data/mods/gen4/moves.ts:605-611,1440-1443` |
| `modify_choice`, Weather Ball | `data/mods/gen3/moves.ts:664-686` |

## src/gen3/items.rs

| Function | Sources |
| --- | --- |
| `item_end_of_turn`, Sitrus Berry | `data/mods/gen3/items.ts:358-371` |
| `item_modify_attack_being_used`, Choice Specs | `data/items.ts:1018-1041`, `data/mods/gen4/items.ts:49-56` |

## src/gen3/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `before_move`, ability of the foe | `data/mods/gen3/scripts.ts:212-214,228-231` |
| `check_move_hit_or_miss` | `data/mods/gen3/scripts.ts:342-387`, `sim/prng.ts:115-117` |
| `apply_boost_instruction` | `data/abilities.ts:523-542,1941-1955,5485-5504`, `data/mods/gen3/moves.ts:639-642`, `data/mods/gen4/moves.ts:1305-1342` |
| `generate_instructions_from_move`, pending switch after a knockout | `sim/battle.ts:2656-2667` |
| `generate_instructions_from_switch` | `data/mods/gen4/moves.ts:1268-1274`, `sim/battle-actions.ts:195-197` |
| `generate_instructions_from_damage` | `data/mods/gen4/moves.ts:430-441`, `data/mods/gen4/abilities.ts:493-497` |
| `run_move`, volatiles of a hit on a Substitute | `sim/battle-actions.ts:1122-1127`, `data/mods/gen4/moves.ts:1310` |
| `add_end_of_turn_instructions` | `data/mods/gen4/moves.ts:1019-1025,1518-1533`, `data/mods/gen4/conditions.ts:134-160`, `sim/battle.ts:408-427,480-491,2869-2875` |
| `POKEMON_RESIDUALS` | `data/mods/gen3/abilities.ts:189-199`, `data/mods/gen4/abilities.ts:417-421,451-455`, `data/mods/gen4/items.ts:233-237`, `data/mods/gen4/moves.ts:737-744,1401-1414,1550-1556`, `data/mods/gen4/conditions.ts:2-6,55-64,105-114` |
| `generate_instructions_from_move`, recharge while the foe is replaced | `data/conditions.ts:364-378`, `sim/battle.ts:2656-2667,3019-3028` |
| `start_truant`, `generate_instructions_from_move` and `add_end_of_turn_instructions`, Truant | `data/mods/gen3/abilities.ts:244-265`, `data/mods/gen3/conditions.ts:24-41`, `data/mods/gen4/conditions.ts:87-98`, `data/conditions.ts:320-322` |

## src/gen3/generate_instructions.rs and src/genx/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `residual_locked_move` | `data/conditions.ts:253-286`, `sim/battle.ts:529-538` |
| `end_interrupted_rampage` | `data/conditions.ts:268-277`, `data/mods/gen4/conditions.ts:115-118`, `data/mods/gen4/moves.ts:1040-1056`, `data/moves.ts:13996-14002` |
| `append_rampage_interruption` | `data/conditions.ts:20-45,162-193,278-281` |
| `rampage_nullified` | `data/abilities.ts:1342-1382,4024-4044,5471-5484,5566-5584` |
| `end_rampage`, Own Tempo and Choice lock | `data/abilities.ts:3145-3154`, `data/conditions.ts:278-281,324-360` |
| PP of a locked turn | `sim/battle-actions.ts:336-349,540-551` |
| `get_instructions_from_status_effects` and the end of Yawn, Sleep Clause | `data/rulesets.ts:1361-1384`, `data/moves.ts:21154-21169` |
| `generate_instructions_from_switch`, no entry ability after the hazards knock out the entrant | `sim/battle-actions.ts:195-212`, `sim/battle.ts:523-528` |
| `generate_instructions_from_switch` and the end of turn, `NEWLYSWITCHED` | `sim/battle-actions.ts:109-116,157`, `sim/battle.ts:1799,2918-2928` |

## tests/test_early_stat_mechanics.rs

| Test | Sources |
| --- | --- |
| `tackle_accuracy_and_evasion_stages` | `data/mods/gen1/scripts.ts:433-463`, `data/mods/gen2/scripts.ts:141-143,217-251`, `data/mods/gen3/scripts.ts:342-387`, `data/moves.ts:18638-18648`, `sim/prng.ts:115-117` |
| `evasion_moves_emit_reversible_boosts` | `data/moves.ts:3991-4005,11927-11950,18621-18635`, `data/mods/gen4/moves.ts:906-911`, `data/mods/gen5/moves.ts:903-907` |
| `charge_turns_skip_accuracy_and_skull_bash_raises_defense_after_gen1`, `gen3_charging_still_spends_extra_pp_against_pressure` | `data/mods/gen1/moves.ts:235-248,329-341,726-736,761-771`, `data/mods/gen2/moves.ts:629-634`, `data/mods/gen3/scripts.ts:196-215`, `data/moves.ts:3588-3612,5900-5923,16629-16652,17228-17256`, `data/abilities.ts:3438-3445` |
| `curse_ignores_accuracy_and_evasion_stages` | `data/moves.ts:3269-3294`, `data/mods/gen2/moves.ts:113-123`, `data/mods/gen4/moves.ts:268-271` |
| `gen3_accuracy_abilities_modify_integer_thresholds_after_stages` | `data/mods/gen3/scripts.ts:342-387`, `data/mods/gen3/abilities.ts:89-97`, `data/mods/gen4/abilities.ts:66-74`, `sim/battle.ts:945-950,2354-2376` |
| `gen3_absorption_uses_the_moves_accuracy` | `data/mods/gen3/scripts.ts:368-391`, `data/mods/gen3/abilities.ts:63-77,266-276`, `data/abilities.ts:5375-5388`, `data/moves.ts:16352-16365,19445-19469` |
| `boosted_stats_cover_every_stage_and_value_through_999`, `swords_dance_at_the_stat_cap_follows_the_generation`, `gen2_curse_still_raises_defense_when_attack_is_capped` | `data/mods/gen1/scripts.ts:65-133`, `data/mods/gen2/scripts.ts:10-87` |
| `gen1_boost_cap_uses_status_drops_until_nullified` | `data/mods/gen1/scripts.ts:59-63,84-132,665-666` |
| `gen1_special_cap_and_reflect_rollover` | `data/mods/gen1/scripts.ts:121-132,859-913` |
| `gen2_shuckle_defense_drop_and_snorlax_attack_cap`, `gen2_thick_club_rollover_and_belly_drum_reaching_the_stat_cap` | `data/mods/gen2/moves.ts:19-49`, `data/mods/gen2/scripts.ts:10-87,636-661` |
| `gen2_damage_stats_apply_items_screens_and_burn_before_rollover` | `data/mods/gen2/scripts.ts:35-65,636-644,652-663`, `data/mods/gen2/moves.ts:556-569` |
| `gen2_critical_damage_doubles_before_the_minimum_and_flat_bonus` | `data/mods/gen2/scripts.ts:652-663,702-705` |
| `gen2_critical_hit_stages_for_all_high_crit_moves_and_focus_energy` | `data/mods/gen2/scripts.ts:538-546`, `data/mods/gen2/moves.ts:5-9,105-112,239-245,293-296,544-552,642-646` |

## src/gen3/items.rs and src/genx/items.rs

| Function | Sources |
| --- | --- |
| `release_choice_lock` | `data/conditions.ts:324-363`, `data/items.ts:971-1041`, `data/mods/gen4/items.ts:33-56`, `data/abilities.ts:1655-1697` |
| `lock_received_choice_item` | `data/mods/gen4/items.ts:33-56`, `data/mods/gen4/conditions.ts:119-125`, `data/moves.ts:19309-19337,19872-19918` |

## src/genx/abilities.rs

| Function | Sources |
| --- | --- |
| `magic_bounce_active`, `reflected_move` | `data/abilities.ts:2438-2466`, `data/mods/gen5/abilities.ts:36-50`, `sim/battle-actions.ts:474-477` |
| `collect_dancer_activations` | `sim/battle-actions.ts:388-390` |
| `dark_type_blocks_prankster` | `sim/battle-actions.ts:474-477,571-588,731-754`, `data/abilities.ts:2438-2460,3426-3432,5546-5554`, `data/moves.ts:3269,5882,13278,19070`, `data/mods/champions/moves.ts:156` |
| `supreme_overlord_fallen`, `record_supreme_overlord_fallen` | `data/abilities.ts:2906-2960,4741-4766`, `sim/battle.ts:629,1035-1046,2618`, `sim/pokemon.ts:879-899` |
| `resolve_foe_boosts`, `activate_mirror_herb` | `sim/battle.ts:2049-2118`, `data/abilities.ts:3042-3088`, `data/items.ts:4170-4216` |
| `ability_on_switch_in` and `ability_on_switch_in_doubles_dispatch`, Special Order | `data/abilities.ts:4467-4476` |
| `ability_on_switch_in_common` and `ability_after_damage_hit`, weather and terrain duration | `data/abilities.ts:1077-1092,1177-1182,1706-1711,1781-1787,2679-2684,3087-3093,3579-3584,3987-4001,4118-4123,4386-4391` |
| `sheer_force_eligible` | `data/abilities.ts:4203-4217`, `data/moves.ts:3632-3650,14084-14099,15636-15664,19396-19444` |
| `ability_end_of_turn` | `data/abilities.ts:1957-1961` |
| `ability_end_of_turn`, Solar Power | `data/abilities.ts:4404-4409` |
| `ability_end_of_turn`, Dry Skin | `data/abilities.ts:1113-1120` |
| `ability_end_of_turn`, Speed Boost | `data/abilities.ts:4454-4461` |
| `end_fainted_strong_weather` | `data/abilities.ts:930-945,954-969,3459-3474`, `sim/battle.ts:582,2622` |
| `ability_modify_attack_against`, moves that do not reach the foe in singles | `sim/battle-actions.ts:554-560,900-909`, `data/abilities.ts:2450-2460` |
| `ability_modify_attack_being_used`, Stench and Toxic Chain | `data/abilities.ts:4613-4627,5102-5110` |
| `ability_before_move_against` and `break_blocking_forme`, Disguise and Ice Face | `data/abilities.ts:970-1016,1970-2026`, `data/mods/gen7/abilities.ts:2-25` |
| `ability_before_move_impl`, Protean and Libero | `sim/battle-actions.ts:494-503,656-658`, `data/abilities.ts:2319-2334,3498-3513`, `data/mods/gen8/abilities.ts:556-567,776-787` |
| `ability_after_damage_hit`, reactions on a knockout hit | `data/abilities.ts:78-89,725-741,811-828,1746-1770,2141-2153,2225-2236,2388-2402,2466-2477,2780-2794,3228-3239,3939-3950,3989-3997,4120-4128,5116-5129`, `data/items.ts:2-21`, `sim/battle-actions.ts:1182-1190`, `data/mods/champions/scripts.ts:582-590`, `sim/pokemon.ts:879-899` |
| `ability_modify_attack_against`, reactions to a damaging hit | `data/abilities.ts:2250-2255,3772-3777,4477-4481,4569-4574,5002-5007,5430-5435`, `sim/battle-actions.ts:1171-1191` |
| `aura_base_power_modifier` | `data/abilities.ts:297-308,836-851,1267-1282`, `data/mods/gen7/abilities.ts:26-33` |
| `ability_modify_attack_being_used`, category, defense target, auras and fainted user | `data/abilities.ts:342-354,384-396,1330-1338,1771-1778,4397-4403,4741-4763,4831-4843,5090-5098`, `data/mods/champions/abilities.ts:118-124`, `sim/battle-actions.ts:568-585`, `sim/side.ts:392-405` |
| `ability_modify_attack_against`, defense target and gen4 absorption | `data/abilities.ts:1579-1586,1698-1705,2344-2352,2535-2542,4647-4655`, `data/mods/gen4/abilities.ts:269-273,488-492` |
| `guaranteed_accuracy_table_matches_showdown`, `guaranteed_accuracy_ignores_singles_accuracy_drops`, `kowtow_cleave_ignores_evasion_in_either_foe_slot`, `support_moves_ignore_accuracy_drops_in_the_second_slot` | `sim/battle-actions.ts:756-812,890-918`, `data/moves.ts:9992-10006,17821-17841`, `data/mods/champions/moves.ts:121-124` |
| `accuracy_combines_stages_with_generation_specific_thresholds`, `accuracy_modifiers_use_showdown_rounding` | `sim/battle-actions.ts:756-812`, `sim/battle.ts:945-950,2354-2375`, `sim/prng.ts:92-117`, `data/mods/gen4/scripts.ts:122-177`, `data/abilities.ts:666-672`, `data/mods/gen4/abilities.ts:66-74` |
| `accuracy_exceptions_follow_the_focused_recipient`, `wide_lens_and_accuracy_protection_respect_suppression` | `data/abilities.ts:2038-2051,2261-2274,2620-2634,2971-2984,5226-5241`, `data/mods/gen5/abilities.ts:32-35`, `data/mods/gen8/abilities.ts:482-486`, `data/moves.ts:2424-2440,3326-3341,6098-6126,11960-11987,15564-15578`, `data/items.ts:7739-7753`, `data/mods/gen4/items.ts:469-477` |
| `evasion_exceptions_distinguish_ability_from_identification` | `data/abilities.ts:2630-2637`, `data/moves.ts:6119-6124,11980-11985` |
| `evasion_moves_and_acupressure_emit_reversible_boosts` | `data/moves.ts:137-167,3450-3484,3991-4005,11927-11958,18621-18635`, `data/mods/gen4/moves.ts:2-25,906-911`, `data/mods/gen5/moves.ts:903-907` |
| `defog_only_drops_evasion_through_substitute_with_effective_infiltrator`, `defog_clears_hazards_without_bypassing_the_recipient_substitute` | `data/moves.ts:3458-3484`, `data/mods/gen4/moves.ts:289-292`, `data/mods/gen5/moves.ts:166-177`, `data/mods/gen7/moves.ts:125-143`, `data/abilities.ts:2132-2135`, `data/mods/champions/abilities.ts:110-116` |
| `body_slam_checks_minimize_before_rolling_accuracy`, `sweet_scent_respects_semi_invulnerability_in_the_other_slot` | `data/moves.ts:1596,11927-11958,16765-16776,18621-18635`, `data/mods/gen5/moves.ts:563-570`, `data/mods/gen6/moves.ts:88-110`, `sim/battle-actions.ts:687-705`, `data/abilities.ts:2971-2980` |
| `hustle_keeps_guaranteed_accuracy_and_reduces_numeric_accuracy`, `no_guard_bypasses_accuracy_for_both_participants_until_suppressed`, `wonder_skin_keeps_guaranteed_status_accuracy` | `data/abilities.ts:1909-1924,2971-2984,5585-5595`, `data/mods/gen3/abilities.ts:89-97`, `data/mods/gen4/abilities.ts:211-220` |
| `absorption_checks_accuracy_only_in_gen4`, `allied_absorption_bypasses_accuracy_while_ability_shield_is_active` | `sim/battle-actions.ts:616-652`, `sim/pokemon.ts:879-899`, `data/abilities.ts:1098-1106,1342-1356,2736-2745,5352-5388`, `data/mods/champions/abilities.ts:39-58`, `data/mods/gen4/abilities.ts:130-151,211-218`, `data/mods/gen4/scripts.ts:122-160` |
| `weather_accuracy_bypasses_stages_until_weather_is_suppressed`, `test_toxic_into_shedinja` | `data/moves.ts:1491-1507,9032-9053,19445-19469,19740-19753`, `data/mods/gen5/moves.ts:939-942`, `data/mods/gen7/moves.ts:1031-1045`, `sim/battle-actions.ts:796-804`, `sim/pokemon.ts:2208-2229` |
| `charging_bypasses_accuracy_but_release_checks_it` | `sim/battle-actions.ts:337-351,756-812`, `data/moves.ts:3588-3612,5900-5923,11749-11772,13312-13337,17228-17256` |
| `singles_ability`, suppression by Gastro Acid and Neutralizing Gas | `sim/pokemon.ts:879-901` |
| `neutralizing_gas_on_start` | `data/abilities.ts:2909-2933` |
| `singles_gastro_acid_fails` | `data/moves.ts:6442-6445` |
| `end_neutralizing_gas`, `end_gastro_acid_target_ability` | `data/abilities.ts:2934-2965`, `data/moves.ts:6451-6457` |
| `entry_volatile_is_active` | `sim/pokemon.ts:2005-2008` |
| `reset_slow_start_counter`, restart when Neutralizing Gas ends | `data/abilities.ts:2934-2965,4312-4316` |
| `neutralizing_gas_faints_on_entry` | `data/abilities.ts:2907-2965`, `sim/battle-actions.ts:228-237`, `sim/battle.ts:2578-2650` |
| `restart_abilities_after_neutralizing_gas`, `ability_on_faint_with_entry_order`, Terrain Seed reactions | `data/abilities.ts:2934-2965,3042-3059`, `sim/battle-actions.ts:120-134`, `sim/battle.ts:2611-2623`, `sim/field.ts:130-156` |
| `singles_ability_start`, Download against a fainted foe | `data/abilities.ts:1017-1035`, `sim/side.ts:392-405` |
| `apply_stance_change`, `ability_on_switch_out`, Stance Change | `data/abilities.ts:4534-4545`, `data/mods/gen6/abilities.ts:87-97`, `sim/pokemon.ts:1414,1581`, `data/mods/champions/scripts.ts:229,348` |

## src/genx/base_stats.rs

| Function | Sources |
| --- | --- |
| `base_stats` and `mega_evolve_target` | `data/pokedex.ts`, `data/mods/gen6/pokedex.ts:18-21`, `megaStone` in `data/items.ts` |
| `base_stats`, Aegislash | `data/pokedex.ts:12803-12834`, `data/mods/gen7/pokedex.ts:182-189` |

## src/genx/choice_effects.rs

| Function | Sources |
| --- | --- |
| `modify_choice`, Clangorous Soul | `data/moves.ts:2510-2526`, `data/mods/champions/moves.ts:121-124` |
| `variable_move_type` | `data/moves.ts:775-810,9763-9788,9825-9844,12499-12520,14638-14674,15038-15057,19272-19303,20699-20744` |
| `choice_special_effect` | `data/moves.ts:13142-13149` |
| `modify_choice` | `data/moves.ts:912-915,1500-1502` |
| `modify_choice` | `data/moves.ts:1500-1502` |
| `modify_choice`, Strength Sap and raising moves against a Substitute | `data/moves.ts:3394,5703,17454,18181,18349,18562` |
| `choice_after_damage_hit`, Clear Smog against a Substitute | `data/moves.ts:2566`, `sim/battle-actions.ts:1122-1127` |
| `run_beat_up_doubles`, reactions of each hit | `data/moves.ts:1150-1168`, `sim/battle-actions.ts:1182-1190` |
| `doubles_move_priority` | `data/mods/gen4/moves.ts:442-449` |

## src/genx/damage_calc.rs

| Function | Sources |
| --- | --- |
| `calculate_damage`, Unseen Fist and Piercing Drill through a shield | `data/mods/champions/abilities.ts:83,126-133`, `data/abilities.ts:3283-3290`, `data/mods/champions/scripts.ts:471-478`, `sim/battle.ts:1324-1333` |
| `volatile_status_modifier`, Protosynthesis and Quark Drive defense target | `data/abilities.ts:3548-3565,3685-3702` |

## src/genx/doubles/targets.rs

| Function | Sources |
| --- | --- |
| File level | `data/moves.ts`, `data/mods/{champions,championsregmb}/moves.ts` |

## src/genx/doubles/options.rs and src/genx/doubles/codec.rs

| Function | Sources |
| --- | --- |
| `choice_target_category`, Pollen Puff under Heal Block | `sim/pokemon.ts:1025-1030`, `sim/side.ts:661-670` |
| `expand_move_choice`, `parse_target`, `adjacentAlly` with a fainted partner | `sim/side.ts:661-670`, `sim/battle.ts:2432-2465,2504-2509` |

## src/genx/doubles/turn.rs

| Function | Sources |
| --- | --- |
| `magic_bounce_reflectors`, `run_target_set` | `data/abilities.ts:2438-2466`, `data/mods/gen5/abilities.ts:36-48`, `sim/battle-actions.ts:523-587,616-651,884-909`, `sim/pokemon.ts:812-869,1553`, `sim/battle.ts:2629` |
| `smart_targets` | `sim/pokemon.ts:778` |
| `finalize_move_branch` | `sim/battle-actions.ts:1039,1066`, `data/items.ts:1692,5172`, `data/moves.ts:3503-3513`, `data/mods/champions/scripts.ts:689,718` |
| `apply_field_move` | `data/moves.ts:13247-13262`, `data/abilities.ts:4437-4443` |
| `run_target_set` | `sim/battle-actions.ts:673`, `sim/battle-actions.ts:959` |
| `execute_move` | `data/moves.ts:6070`, `data/moves.ts:14627`, `data/moves.ts:17791`, `sim/battle-actions.ts:284-292`, `sim/battle.ts:2523-2548` |
| `execute_ready_move` | `sim/battle-actions.ts:353,403` |
| `apply_move_effect` | `data/moves.ts:15506-15524`, `sim/battle-queue.ts:282,301-306`, `data/mods/champions/moves.ts:289-320` |
| `run_target_set`, faint order of Final Gambit | `data/moves.ts:5307-5326`, `sim/battle.ts:2677-2683` |
| `move_step` | `data/items.ts:5348-5353`, `data/items.ts:4941-4945`, `data/items.ts:1744-1748` |
| `transform` | `sim/battle-actions.ts:1956-1973`, `data/pokedex.ts:837-850`, `data/abilities.ts:1179-1186`, `sim/field.ts:130-156` |
| `finish_switch_phase` | `sim/battle.ts:2993-3002`, `sim/battle-queue.ts:183-189` |
| `switch_step`, Protect streak of a Pokémon that comes in after the turn | `data/conditions.ts:443-466`, `sim/battle-actions.ts:134` |
| `fractional_priorities` | `data/items.ts:1247-1262` |
| `record_missing_fallen_counts` | `data/abilities.ts:4743-4750`, `sim/battle.ts:2618` |
| `clear_damage_dealt` | `sim/battle.ts:1737-1744` |
| `quick_draw_and_claw_emit_at_most_two_paths_before_turn_deduplication` | `data/abilities.ts:3736-3745`, `data/items.ts:5015-5028` |
| `run_target_set`, Stance Change | `data/abilities.ts:4534-4545`, `sim/battle-actions.ts:503`, `data/moves.ts:9924-9926` |

## src/genx/generate_instructions.rs

| Function | Sources |
| --- | --- |
| `prepare_doubles_move`, `encore_and_taunt_before_move` | `data/moves.ts:4730`, `sim/battle-actions.ts:284-292` |
| `generate_doubles_switch_in` | `data/items.ts:1733-1738` |
| `resolve_singles_hit`, reflected status and pivot effects | `sim/battle-actions.ts:616-651`, `data/moves.ts:3651-3692,13170-13189,15598,19598-19613`, `data/mods/gen6/moves.ts:84-90`, `data/mods/champions/moves.ts:216-228,1011-1014` |
| `generate_instructions_from_side_conditions`, Light Clay | `data/moves.ts:842-850,10331-10339,14856-14864` |
| `set_weather_from`, `set_terrain_from` | `data/conditions.ts:480-489,550-559,632-641,670-679,700-709`, `data/moves.ts:4514-4521,7690-7697,12172-12179,14111-14118`, `sim/field.ts:46-87,128-155` |
| `crit_rate`, Scope Lens | `data/items.ts:5580-5590`, `data/moves.ts:4086,5998`, `sim/battle-actions.ts:1680-1704` |
| `generate_doubles_switch_in`, `entry_ability_branches`, `activate_entry_terrain_seeds` | `data/items.ts:1733-1738,1811-1828,2607-2624,4220-4237,4929-4946`, `sim/field.ts:130-156`, `sim/battle-actions.ts:230-244` |
| `check_move_hit_or_miss`, `generate_instructions_from_move`, `prepare_doubles_move`, Glaive Rush exposure | `data/moves.ts:6653-6684`, `sim/battle-actions.ts:312,802` |
| `generate_instructions_from_switch_pair`, `switch_in_replacements`, `moves_first` on two switches | `sim/battle-queue.ts:177-183`, `sim/battle-actions.ts:228-237`, `sim/battle.ts:419-425,464-471,967-1031,2731`, `sim/pokemon.ts:662-669`, `data/mods/gen4/scripts.ts:6`, `data/mods/champions/scripts.ts:219`, `data/abilities.ts:3515`, `data/items.ts:7718-7726` |
| `install_switch`, Protect streak of a fainted Pokémon | `data/conditions.ts:443-466`, `sim/battle.ts:2629`, `sim/pokemon.ts:1556` |
| `champions_stalwart` | `data/mods/champions/abilities.ts:110-117` |
| `substitute_stops_status_move` | `data/moves.ts:18349`, `data/mods/gen5/moves.ts:855`, `data/abilities.ts:2132-2135`, `data/mods/champions/abilities.ts:110-117` |
| `generate_doubles_hit`, status moves and gen4 Acupressure against a Substitute | `data/moves.ts:18349`, `data/mods/gen4/moves.ts:2,1310`, `data/mods/gen5/moves.ts:855` |
| `apply_custom_hit`, direct stage changes, Spectral Thief and Take Heart | `data/moves.ts:7978,8453,13787,14216,17418,18936,19662,20343`, `data/mods/gen5/moves.ts:641`, `sim/battle-actions.ts:847-874` |
| `random_hit_effects`, Acupressure and older Conversion | `data/moves.ts:137,2798`, `data/mods/gen4/moves.ts:2,187`, `data/mods/gen5/moves.ts:125` |
| `change_move_types`, temporary type moves | `data/moves.ts:2157,2798,10745,14888,17190`, `data/mods/gen4/moves.ts:168`, `data/mods/gen5/moves.ts:96,816`, `sim/pokemon.ts:2131-2170` |
| `apply_ability_move`, ability moves and Ability Shield | `data/moves.ts:3819,4865,15328,16486,16594,21063`, `data/items.ts:2-17`, `data/abilities.ts:4312-4342`, `sim/battle.ts:1335-1368`, `sim/pokemon.ts:1930-1971` |
| `target_blocks_custom_hit`, semi-invulnerability and No Guard | `sim/battle-actions.ts:621,687-710`, `data/abilities.ts:1631,2971` |
| `boost_grass_target`, Flower Shield and Rototiller, and `apply_field_move`, Magnetic Flux and Gear Up | `data/moves.ts:5854,6484,10833,15468` |
| `swap_raw_attack_and_defense`, Power Trick and Power Shift | `data/moves.ts:13725,13816`, `data/mods/champions/moves.ts:763` |
| `apply_doubles_boosts`, drops through a Substitute | `data/moves.ts:13408-13424,18349` |
| `apply_hit_effects`, volatiles of a hit on a Substitute | `sim/battle-actions.ts:1122-1127,1251-1255` |
| `get_instructions_from_secondaries`, hit reactions behind a Substitute | `data/abilities.ts:2251,3773,4570,5003,5431`, `data/items.ts:64,762` |
| `apply_boost_with_abilities`, drops blocked for the foe | `data/abilities.ts:523,678,1559,1941,5485`, `data/items.ts:1076`, `sim/battle.ts:2066-2068` |
| `generate_instructions_from_damage` | `data/moves.ts:3503-3504`, `sim/pokemon.ts:758` |
| `forme_absorbs_hit`, the hit that Disguise or Ice Face blocks | `data/abilities.ts:970-1016,1970-2026`, `sim/battle-actions.ts:720-727,1030,1084-1196` |
| `run_doubles_damaging_hit`, faint order of contact reactions in gen5 and gen6 | `data/mods/gen6/abilities.ts:9-16,24-31,79-86`, `sim/battle.ts:2211-2224` |
| `apply_protect`, `shield_blocks` | `sim/battle.ts:1324-1333`, `data/moves.ts:1009,2047,9937,12903,13990,16433,17563` |
| `stop_at_shield` | `data/moves.ts:1008,2046,9936,12902,16432,17562`, `data/mods/gen7/moves.ts:496-523` |
| `target_is_immune_to_attack_type` | `sim/battle-actions.ts:618-662`, `sim/pokemon.ts:2258` |
| `psychic_terrain_blocks` | `data/moves.ts:14100-14134`, `sim/battle-actions.ts:897-910` |
| `apply_doubles_protection`, `field_fails_move` | `sim/battle-actions.ts:554-556,618-662`, `data/moves.ts:17909-17911`, `data/conditions.ts:523-530,601-608` |
| `generate_instructions_from_move_impl`, PP that Pressure takes for Sticky Web | `data/abilities.ts:3438-3450`, `data/moves.ts:17942-17963`, `sim/pokemon.ts:866-874` |
| `finish_protected_move` | `sim/battle-actions.ts:618-651,709-719`, `data/moves.ts:8904-8919` |
| `uncloaked_secondaries` | `data/items.ts:1213-1222` |
| `add_doubles_end_of_turn_instructions` | `data/items.ts:1749-1754` |
| `expire_terrain` | `sim/battle.ts:499-567,1205-1234`, `data/moves.ts:4551,7726,12208,14149` |
| `add_end_of_turn_instructions`, Speed and residual order in singles | `sim/battle.ts:408-427,480-585,973-1030,2869-2875`, `sim/pokemon.ts:662-669`, `data/mods/gen4/conditions.ts:2-6,55-64,106-114,134-158`, `data/mods/gen4/moves.ts:737-744,1019-1025,1518-1533,1550-1556`, `data/mods/gen4/items.ts:19-23,233-237,456-459`, `data/mods/gen4/abilities.ts:27-34,220-229,417-421,451-455` |
| `singles_residual`, recovery, weather and late items | `data/conditions.ts:15,133,155,228,381,509,541,587,623,658,688`, `data/abilities.ts:320-331,1926-1937,3332-3340,4188-4199`, `data/items.ts:550-551,3358-3359,5778-5782,6375-6379`, `data/moves.ts:7717-7726,10223-10238,13272-13279,15650-15657,20946-20953,21165-21178` |
| `singles_residual`, partial trap of a fainted trapper | `data/conditions.ts:222-245`, `data/mods/gen5/conditions.ts:14-22` |
| `active_trap_source`, `residual_on_focused_slot`, partial trap after its source leaves | `data/conditions.ts:233-251`, `data/mods/gen5/conditions.ts:14-22`, `sim/battle-actions.ts:157`, `sim/battle.ts:1799`, `sim/pokemon.ts:2005-2007` |
| `finish_rampage_after_move`, Lum Berry after fatigue | `data/conditions.ts:268-281`, `data/mods/gen4/conditions.ts:115-118`, `data/items.ts:3569-3577`, `sim/battle-actions.ts:365-369` |
| `singles_status_residual`, Toxic counter under Magic Guard | `data/conditions.ts:138-160`, `data/abilities.ts:2466-2472` |
| `residual_events`, effects that share an order | `sim/battle.ts:419-425`, `data/moves.ts:7717-7718`, `data/abilities.ts:321-322,1819-1820,1927-1928,4189-4190,4455-4456`, `data/items.ts:550-551,2161-2162,3358-3359,6375-6376` |
| `get_effective_speed` (Unburden) | `data/abilities.ts:5259-5264`, `sim/pokemon.ts:879-897` |
| `singles_unburden_tracks_item_loss_and_turn_order` | `data/abilities.ts:5247-5264`, `data/moves.ts:9966-9986,19872-19910`, `data/items.ts:2281,2607,5770,7684`, `data/mods/gen4/items.ts:147` |
| `damage_after_survival` | `data/moves.ts:4828-4839`, `data/abilities.ts:4684-4700`, `data/items.ts:2281-2297`, `data/mods/gen4/abilities.ts:493-497`, `sim/battle.ts:376-379`, `sim/pokemon.ts:879-907` |
| `Gen4FocusSash` | `data/mods/gen4/items.ts:147-166`, `sim/battle-actions.ts:1058-1071` |
| `survival_effects_leave_nonlethal_damage_unchanged`, `sturdy_survives_lethal_damage_from_gen5_unless_suppressed`, `focus_sash_is_used_only_when_active_and_needed` | `data/moves.ts:4828-4839`, `data/abilities.ts:4684-4700`, `data/items.ts:2281-2297`, `data/mods/gen4/items.ts:147-166`, `sim/battle.ts:376-379`, `sim/pokemon.ts:879-907` |
| `double_kick_consumes_focus_sash_and_faints_on_second_hit_from_gen5` | `data/moves.ts:3936-3950`, `data/items.ts:2281-2297`, `data/mods/gen4/items.ts:147-166` |
| `shedinja_spends_focus_sash_and_faints_on_the_next_attack` | `data/items.ts:2281-2297`, `data/mods/gen4/items.ts:147-166`, `data/moves.ts:9966-9995` |
| `immune_to_status` | `data/abilities.ts:2293-2306,4267-4279`, `data/mods/gen4/abilities.ts:259-268`, `sim/pokemon.ts:1691-1692` |
| `get_effective_speed` | `data/abilities.ts:4349-4353`, `sim/field.ts:101-124` |
| `pursuit_intercepts` | `data/moves.ts:1108-1112,16192-16196`, `sim/battle-actions.ts:62-77` |
| `generate_instructions_from_move_pair`, damage record cleared when a turn starts | `sim/battle.ts:1737-1744,3014-3032` |
| `get_instructions_from_pursuit_hitting_switching_target` | `data/moves.ts:14378-14385`, `data/abilities.ts:4487-4506`, `sim/battle.ts:1799` |
| `cancel_pivot` | `sim/battle-actions.ts:62-77`, `sim/battle.ts:2969-2979` |
| `run_mega_evolutions`, priority and Speed of the moves on a Mega Evolution turn | `sim/battle-queue.ts:258,275`, `sim/battle.ts:2929-2941,2996-3001`, `data/mods/champions/scripts.ts:2` |
| `run_move`, pivot after the damage to its user | `sim/battle-actions.ts:1370-1372`, `sim/pokemon.ts:1603-1608`, `sim/battle.ts:2924-2958` |
| `team_preview_faint_unselected` | `sim/side.ts:1042`, `sim/battle.ts:2618,2821-2828` |
| `generate_instructions_from_move`, recharge while the foe is replaced | `data/conditions.ts:364-378`, `data/mods/gen4/conditions.ts:126-133` |
| `loaf_from_truant`, `start_truant_rest`, Truant from gen5 | `data/abilities.ts:5193-5213`, `data/conditions.ts:320-322,364-378`, `sim/pokemon.ts:879-901`, `sim/battle.ts:896-904` |
| `generate_instructions_from_move`, `residual_truant`, `mark_arriving_truant`, Truant in gen4 | `data/mods/gen4/abilities.ts:568-581`, `data/mods/gen4/conditions.ts:38-53,87-98`, `data/abilities.ts:5194-5199`, `sim/battle.ts:629,1799`, `sim/battle-actions.ts:157`, `sim/pokemon.ts:879-901,1373,1963-1966` |
| `STANCE_CHANGE_BEFORE_STATUS`, `prepare_doubles_move`, `generate_instructions_for_attempted_move`, `existing_status_conditions`, `generate_instructions_after_status_checks`, Stance Change | `data/abilities.ts:4534-4545`, `data/mods/gen6/abilities.ts:87-97`, `sim/battle-actions.ts:312,503`, `data/moves.ts:9924-9926` |
| `doubles_may_move_again`, `get_instructions_from_volatile_statuses`, Flinch after acting | `data/conditions.ts:198-206`, `data/abilities.ts:2154-2157`, `data/moves.ts:9646-9672` |

## src/genx/items.rs

| Function | Sources |
| --- | --- |
| `change_held_item`, `unburden_activation` | `data/abilities.ts:5247-5257`, `sim/pokemon.ts:1827,1867,1873-1887` |
| `define_items`, Champions item names | `data/mods/champions/items.ts`, `data/items.ts` |
| `focused_has_item` | `sim/pokemon.ts:900-907,1917-1924` |
| `judgment_plate_type` | `data/moves.ts:9825-9844`, `sim/pokemon.ts:900-907` |
| `activate_focused_terrain_seed` | `data/items.ts:1811,2607,4220,4929`, `sim/field.ts:130-156`, `sim/pokemon.ts:1833-1867` |
| `quick_claw_probability` | `sim/battle-queue.ts:249` |
| `activate_terrain_seed` | `data/items.ts:1811-1830`, `sim/pokemon.ts:1857-1866`, `data/abilities.ts:5247-5252` |
| `item_modify_attack_against`, Absorb Bulb and Cell Battery | `data/items.ts:58-74,756-772`, `data/abilities.ts:1979-1986`, `sim/battle-actions.ts:1171-1191` |
| `item_end_of_turn` | `data/items.ts:552-558,2163-2165,6377-6379`, `data/abilities.ts:2467-2472`, `sim/pokemon.ts:1691-1692` |
| `apply_choice_lock` | `sim/pokemon.ts:900-907`, `sim/battle.ts:624-628` |
| `item_before_move_user`, Punching Glove | `data/items.ts:4964-4982` |

## src/genx/state.rs

| Function | Sources |
| --- | --- |
| `Pokemon::item_can_be_removed_with`, Sticky Hold after a knockout | `data/abilities.ts:2478-2501,4633-4646`, `data/mods/gen4/abilities.ts:479-487`, `data/moves.ts:19318-19333`, `sim/pokemon.ts:1873-1887` |
| `choice_lock_suspended` | `data/conditions.ts:349-363`, `sim/pokemon.ts:900-907` |

## src/genx/state.rs and src/gen3/state.rs

| Function | Sources |
| --- | --- |
| `weather_is_active` and `get_weather`, fainted Cloud Nine or Air Lock | `sim/field.ts:106-116` |

## src/state.rs

| Function | Sources |
| --- | --- |
| `rampage_move_index` | `sim/pokemon.ts:970-1009,1105-1108`, `data/conditions.ts:282-285` |
| `count_confused_attempt` | `data/conditions.ts:162-196`, `data/mods/gen1/conditions.ts:130-165`, `data/mods/gen2/conditions.ts:116-156`, `data/mods/gen4/conditions.ts:65-86`, `data/mods/gen6/conditions.ts:19-40` |
| `Pokemon::validate` | `sim/team-validator.ts:1316`, `data/mods/gen1/pokedex.ts`, `data/mods/gen1/typechart.ts`, `data/mods/gen2/typechart.ts` |
| `Move::validate` | `data/mods/gen1/moves.ts`, `data/mods/gen2/moves.ts`, `data/mods/gen3/moves.ts`, `data/moves.ts` |
| `ActiveSlot::validate_common` | `data/mods/gen3/moves.ts:627` |
| `State::validate_saved_moves` | `sim/side.ts:624` |
| `State::validate_team_preview` | `sim/battle.ts:2012-2038` |
| `StateWeather::validate`, `StateTerrain::validate`, `StateTrickRoom::validate` | `data/moves.ts:4514-4520,19956-19965` |

## tests/test_battle_mechanics.rs

| Function | Sources |
| --- | --- |
| `test_status_orbs_do_not_overwrite_existing_status` | `data/items.ts:2163-2165,6377-6379`, `sim/pokemon.ts:1691-1692` |
| `test_partial_trap_ends_without_damage_once_the_trapper_faints` | `data/conditions.ts:222-245`, `data/mods/gen5/conditions.ts:14-22` |
| `test_primal_weather_ends_when_its_only_holder_faints`, `test_primal_weather_stays_while_another_holder_is_active`, `test_primal_weather_ends_before_the_next_move`, `test_primal_weather_ends_on_a_residual_faint_before_hydration` | `data/abilities.ts:930-945,954-969,3459-3474`, `sim/battle.ts:582,2622` |
| `test_magicguard_advances_the_toxic_counter_without_damage` | `data/conditions.ts:138-160`, `data/abilities.ts:2466-2472` |
| `test_dryskin_end_of_turn_follows_the_weather` | `data/abilities.ts:1113-1120`, `sim/field.ts:106-116` |
| `test_fainted_cloud_nine_no_longer_suppresses_the_weather` | `sim/field.ts:106-116` |
| `test_inactive_leafguard_and_shields_down_do_not_replace_a_status` | `data/abilities.ts:2293-2306,4267-4279`, `data/moves.ts:21154-21158`, `sim/pokemon.ts:1691-1692` |
| `test_inactive_leafguard_and_shields_down_keep_other_status_immunities` | `data/moves.ts:12180-12186,15598-15609,18348-18351`, `sim/pokemon.ts:2299-2319` |
| `test_leafguard_blocks_status_in_sun_and_harsh_sun` | `data/abilities.ts:2293-2300` |
| `test_sheer_force_leaves_moves_without_secondary_effects_unchanged` | `data/abilities.ts:4203-4217` |
| `test_sheer_force_boosts_attacks_and_removes_their_secondary_effects` | `data/abilities.ts:4203-4217`, `data/moves.ts:14084-14099,15636-15664,19396-19444` |
| `test_future_strikes_do_not_depend_on_the_active_pokemon`, `test_futuresight_applies_the_modifiers_of_both_pokemon`, `test_auroraveil_reduces_futuresight`, `test_doomdesire_strikes_later_as_a_steel_move`, `test_doomdesire_is_scheduled_only_without_a_pending_strike` | `data/conditions.ts:400-425`, `data/moves.ts:3852-3884,6397-6432`, `data/mods/gen4/moves.ts:331-365` |
| `test_infiltrator_futuresight_ignores_screens_from_gen6`, `test_normalize_futuresight_uses_a_normal_gem_from_gen6` | `data/conditions.ts:409-414`, `data/items.ts:4344-4356` |
| `test_futuresight_that_does_not_hit_keeps_the_berry_and_the_gem` | `sim/battle-actions.ts:595-652` |
| `test_air_lock_of_the_replacement_suppresses_sand_for_futuresight`, `test_neutralizing_gas_of_the_replacement_suppresses_filter_for_futuresight` | `sim/field.ts:106-116`, `sim/pokemon.ts:879-897` |
| `test_blizzard_cannot_miss_in_snow` | `data/moves.ts:1500-1502` |
| `test_slush_rush_moves_first_in_snow` | `data/abilities.ts:4349-4353` |
| `test_icebody_heals_in_snow` | `data/abilities.ts:1957-1961` |
| `test_cloud_nine_suppresses_slush_rush_blizzard_and_ice_body_in_snow` | `sim/field.ts:101-124` |
| `test_speed_boost_starts_the_turn_after_the_holder_switches_in`, `test_speed_boost_acts_on_a_lead_at_the_end_of_the_first_turn`, `test_speed_boost_skips_a_holder_that_enters_through_a_pivot`, `test_speed_boost_skips_a_holder_that_is_dragged_in`, `test_speed_boost_acts_on_a_replacement_at_the_end_of_its_first_full_turn`, `test_newly_switched_holder_is_remembered_across_a_pivot_of_the_other_side` | `data/abilities.ts:4454-4461`, `sim/battle-actions.ts:157`, `sim/battle.ts:1799` |
| `test_pursuit_knocking_out_uturn_user_ends_the_turn_before_the_replacement` | `data/moves.ts:14403-14437`, `data/mods/gen4/moves.ts:1063-1101`, `sim/battle-actions.ts:62-77`, `sim/battle.ts:2969-2979` |
| `test_pursuit_knocking_out_side_two_uturn_user_ends_the_turn` | `data/moves.ts:14403-14437`, `data/mods/gen4/moves.ts:1063-1101`, `sim/battle-actions.ts:62-77`, `sim/battle.ts:2969-2979` |
| `test_uturn_user_surviving_pursuit_switches_before_the_end_of_the_turn` | `data/moves.ts:14403-14437`, `data/mods/gen4/moves.ts:1063-1101`, `sim/battle-actions.ts:62-77`, `sim/battle.ts:2969-2979` |
| `test_uturn_user_fainting_to_rocky_helmet_is_replaced_after_the_turn`, `test_slower_uturn_user_fainting_to_rocky_helmet_is_replaced_after_the_turn`, `test_side_two_uturn_user_fainting_to_rocky_helmet_does_not_request_a_switch`, `test_uturn_that_knocks_out_the_foe_and_its_user_requests_both_replacements`, `test_uturn_user_surviving_rocky_helmet_switches_before_the_foe_moves` | `data/items.ts:5327-5332`, `sim/battle-actions.ts:1370-1372`, `sim/pokemon.ts:1603-1608`, `sim/battle.ts:2924-2958` |
| `test_voltswitch_user_fainting_to_life_orb_is_replaced_after_the_turn`, `test_slower_voltswitch_user_fainting_to_life_orb_is_replaced_after_the_turn` | `data/items.ts:3433-3437`, `data/mods/gen4/items.ts:242-264`, `sim/pokemon.ts:1603-1608`, `sim/battle.ts:2924-2958` |
| `test_uturn_user_fainting_to_rough_skin_is_replaced_after_the_turn` | `data/abilities.ts:2225-2231,3939-3945`, `data/mods/gen4/abilities.ts:383-390`, `sim/pokemon.ts:1603-1608`, `sim/battle.ts:2924-2958` |
| `test_baton_pass_completes_before_pursuit_hits_the_replacement` | `data/moves.ts:1108-1112,14378-14385`, `sim/battle-actions.ts:62-77` |
| `test_side_two_baton_pass_completes_before_pursuit_hits_the_replacement` | `data/moves.ts:1108-1112,14378-14385`, `sim/battle-actions.ts:62-77` |
| `test_stakeout_doubles_pursuit_against_the_baton_pass_replacement` | `data/abilities.ts:4487-4506`, `data/moves.ts:1108-1112,14378-14385`, `sim/battle-actions.ts:157` |
| `test_shed_tail_completes_before_pursuit_hits_the_replacement_substitute` | `data/moves.ts:16192-16196`, `sim/battle-actions.ts:62-77` |
| `test_stakeout_does_not_double_pursuit_against_a_leaving_pokemon` | `data/abilities.ts:4487-4506`, `sim/battle.ts:1799` |
| `test_terastallized_pursuit_against_a_leaving_pokemon_doubles_before_the_minimum_power` | `data/moves.ts:14378-14385`, `sim/battle-actions.ts:1717-1725` |
| `test_pursuit_called_by_sleep_talk_hits_the_entering_pokemon_with_normal_power` | `data/moves.ts:14378-14385`, `data/abilities.ts:4487-4506` |
| `test_replacement_of_a_fainted_protector_starts_without_its_streak`, `test_replacement_after_a_residual_knockout_starts_without_a_protect_streak`, `test_protector_knocked_out_by_a_residual_in_the_same_turn_leaves_no_streak`, `test_double_knockout_clears_both_protect_streaks`, `test_protect_streak_is_not_inherited_when_the_switched_in_pokemon_faints_first` | `data/conditions.ts:443-466`, `sim/battle.ts:2629`, `sim/pokemon.ts:1556` |
| `test_protect_streak_stays_with_the_pokemon_that_was_not_replaced`, `test_voluntary_switch_resets_the_protect_streak_at_the_end_of_the_turn`, `test_pivot_moves_reset_the_protect_streak_at_the_end_of_the_turn` | `data/conditions.ts:443-466`, `sim/battle-actions.ts:134`, `sim/pokemon.ts:1267-1288,1556` |
| `test_wind_rider_is_immune_to_blizzard_and_air_cutter` | `data/moves.ts:236-249,1491-1510`, `data/abilities.ts:5540-5565` |
| `test_sharpness_boosts_air_cutter_and_fury_cutter` | `data/moves.ts:236-249,6311-6343`, `data/abilities.ts:4175-4187` |
| `test_swagger_accuracy_follows_the_generation` | `data/moves.ts:18562-18579`, `data/mods/gen6/moves.ts:144-147` |
| `test_take_down_recoil_is_a_quarter_of_the_damage` | `data/moves.ts:18922-18935`, `sim/battle-actions.ts:1443-1444` |
| `test_mega_speed_decides_the_move_order_after_gen6`, `test_mega_that_loses_speed_moves_by_its_new_speed_after_gen6`, `test_two_mega_evolutions_order_moves_by_both_new_speeds_after_gen6`, `test_mega_weather_speeds_up_the_other_side_from_gen8`, `test_first_mega_keeps_its_speed_when_the_second_changes_the_weather_before_gen8`, `test_mega_that_gains_prankster_has_no_priority_that_turn_in_gen6`, `test_mega_that_loses_prankster_keeps_priority_that_turn_in_gen6` | `sim/battle-queue.ts:258,275`, `sim/battle.ts:2929-2941,2996-3001` |
| `leech_seed_ignores_overcoat_but_not_grass_immunity` | `data/moves.ts:10209-10243` |
| `test_starmie_mega_has_showdown_attack` | `data/pokedex.ts:2747-2762` |
| `test_garchomp_mega_z_levitates_over_earthquake` | `data/pokedex.ts:8183-8197`, `sim/pokemon.ts:2170-2182` |
| `test_tatsugiri_mega_evolution_starts_special_order` | `data/abilities.ts:4467-4476`, `data/pokedex.ts:18728-18772`, `sim/pokemon.ts:1505-1512` |
| `test_special_order_raises_special_attack_on_switch_in` | `data/abilities.ts:4467-4476` |
| `test_greninja_bond_mega_evolves_into_greninja_mega` | `data/items.ts:2637-2645` |
| `test_alakazam_mega_special_defense_follows_the_generation` | `data/pokedex.ts:1616-1630`, `data/mods/gen6/pokedex.ts:18-21` |
| `armor_cannon_lowers_the_users_defenses_only_on_a_hit` | `data/moves.ts:524-541` |
| `test_glaiverush_user_takes_double_damage_later_in_the_turn`, `test_glaiverush_exposure_makes_attacks_certain_and_doubled_until_the_user_acts`, `test_glaiverush_leaves_the_user_exposed_only_when_it_hits`, `test_glaiverush_exposure_ends_on_a_lost_action_but_not_while_waiting`, `test_glaiverush_exposure_does_not_make_a_bounced_move_certain` | `data/moves.ts:6653-6684`, `sim/battle-actions.ts:312,802` |
| `test_unseenfist`, `test_champions_protect_breakers_deal_full_damage_without_protection`, `test_champions_protect_breakers_deal_a_quarter_through_a_shield`, `test_champions_protect_breakers_leave_moves_without_contact_unchanged`, `test_champions_protect_breakers_damage_rolls_match_showdown` | `data/mods/champions/abilities.ts:83,126-133`, `data/abilities.ts:3283-3290`, `data/mods/champions/scripts.ts:471-478`, `sim/battle.ts:1324-1333` |
| `test_recharge_waits_while_the_knocked_out_target_is_replaced`, `test_recharge_waits_for_the_replacement_of_a_slower_pivot_user` | `data/conditions.ts:364-378`, `data/mods/gen4/conditions.ts:126-133` |
| `test_truant_still_loafs_after_waiting_for_a_faster_pivot_user`, `test_truant_alternates_after_a_status_move`, `test_truant_loafs_after_hitting_an_immunity_or_protect`, `test_truant_loafs_after_a_miss`, `test_truant_loafs_after_full_paralysis`, `test_truant_loafs_after_a_flinch`, `test_truant_does_not_loaf_after_sleeping_through_the_turn`, `test_truant_loafs_after_sleep_talk` | `data/abilities.ts:5193-5213`, `data/mods/gen4/abilities.ts:568-581` |
| `test_truant_rest_turn_aborts_a_two_turn_move` | `data/abilities.ts:5193-5213`, `data/mods/gen4/abilities.ts:568-581`, `data/conditions.ts:320-322` |
| `test_truant_keeps_alternating_while_the_holder_sleeps`, `test_truant_alternates_while_the_holder_keeps_using_sleep_talk`, `test_truant_rest_turn_lets_a_sleeping_holder_wake_up`, `test_truant_rest_turn_still_rolls_to_thaw_a_frozen_holder` | `data/mods/gen4/abilities.ts:568-581`, `data/mods/gen4/conditions.ts:38-53,87-98` |
| `test_truant_copied_by_transform_acts_before_it_loafs` | `data/mods/gen4/abilities.ts:568-581`, `data/abilities.ts:5194-5199`, `sim/pokemon.ts:1373,1963-1966` |
| `test_truant_holder_that_switches_in_acts_before_it_loafs`, `test_truant_holder_that_switches_in_before_a_pivot_acts_before_it_loafs` | `data/abilities.ts:5193-5213`, `data/mods/gen4/abilities.ts:568-581`, `sim/battle.ts:1799`, `sim/battle-actions.ts:157` |
| `test_truant_is_not_started_while_the_ability_is_suppressed` | `data/abilities.ts:5193-5213`, `sim/pokemon.ts:879-901`, `sim/battle.ts:896-904` |
| `test_gigaimpact_with_truant_only_sets_mustrecharge` | `data/conditions.ts:364-378`, `data/abilities.ts:5193-5213` |
| `test_disguise_block_keeps_the_effects_of_the_hit`, `test_disguise_block_lets_the_attacker_pivot`, `test_knock_off_removes_the_item_through_disguise_and_ice_face`, `test_fixed_damage_is_blocked_by_disguise_and_ice_face`, `test_counter_moves_are_blocked_by_disguise`, `test_blocked_hit_still_forces_recharge` | `data/abilities.ts:970-1016,1970-2026`, `sim/battle-actions.ts:1084-1196` |
| `test_multi_hit_move_only_loses_the_hit_on_the_disguise`, `test_multi_hit_move_after_ice_face_uses_the_noice_defense`, `test_substitute_takes_the_hit_without_breaking_disguise_or_ice_face`, `test_disguise_breaks_on_the_hit_following_a_broken_substitute` | `data/abilities.ts:970-1016,1970-2026`, `sim/battle-actions.ts:1030,1084-1196` |
| `test_immune_moves_leave_disguise_intact`, `test_protect_leaves_disguise_and_ice_face_intact`, `test_damage_rolls_against_disguise_and_ice_face`, `test_physical_tera_blast_is_blocked_by_ice_face` | `data/abilities.ts:970-1016,1970-2026`, `sim/battle-actions.ts:720-727` |
| `test_prankster_hazards_ignore_psychicterrain`, `test_prankster_weather_move_ignores_psychicterrain` | `data/moves.ts:14100-14134`, `sim/battle-actions.ts:897-910` |
| `test_pressure_charges_extra_pp_for_hazards_and_field_moves_but_sticky_web` | `data/abilities.ts:3438-3450`, `data/moves.ts:17942-17963`, `sim/pokemon.ts:866-874` |
| `test_air_balloon_pops_on_the_blocked_hit`, `test_life_orb_and_rocky_helmet_apply_to_the_blocked_hit` | `data/items.ts:185-210,3424-3442,5321-5335` |
| `test_weakness_policy_stays_on_the_blocked_hit` | `data/abilities.ts:970-1016`, `data/items.ts:7622-7640` |
| `drag_resolves_the_wish_in_the_incoming_slot`, `test_pending_healing_wish_activates_when_dragged_in` | `data/moves.ts:8371-8385,10587-10605,15162-15173,17830-17840`, `data/items.ts:5172-5191`, `data/mods/gen7/moves.ts:323-336,542-558`, `data/mods/gen4/moves.ts:650-672,779-807,1281-1294`, `sim/battle-actions.ts:194-238`, `sim/battle.ts:2879-2888` |

## tests/test_choice_lock.rs

| Function | Sources |
| --- | --- |
| `a_foe_that_takes_a_choice_item_frees_every_move` | `data/conditions.ts:349-363`, `data/moves.ts:9966-9991,19309-19337` |
| `giving_a_choice_item_away_with_trick_frees_the_user`, `a_second_choice_item_locks_the_move_used_after_it`, `trick_between_identical_choice_items_resets_both_locks` | `data/moves.ts:18651-18697,19872-19918`, `data/items.ts:971-1041`, `data/mods/gen4/items.ts:33-56` |
| `other_locks_survive_losing_the_choice_item`, `embargo_keeps_rampage_and_gorilla_tactics_locks` | `data/conditions.ts:253-286`, `data/abilities.ts:1655-1697` |
| `embargo_suspends_the_choice_lock_until_it_ends`, `embargo_suspends_the_choice_lock_of_a_slot` | `data/conditions.ts:349-363`, `sim/pokemon.ts:900-907` |
| `a_trick_called_by_sleep_talk_locks_sleep_talk` | `data/moves.ts:16870-16906,19872-19918`, `data/mods/gen4/items.ts:33-56`, `data/mods/gen4/conditions.ts:119-125` |
| `flinging_a_choice_item_frees_every_move` | `data/moves.ts:5739-5792` |
| `a_trick_on_the_partner_frees_the_user` | `data/moves.ts:19872-19918` |
| `bestowing_a_choice_item_frees_every_move` | `data/moves.ts:1237-1263` |
| `magician_and_symbiosis_free_the_holder_they_take_from` | `data/abilities.ts:2478-2501,4849-4868` |

## tests/test_bss_mechanics.rs

| Function | Sources |
| --- | --- |
| `bss_preview_unselected_do_not_boost_last_respects_or_supreme_overlord` | `data/moves.ts:10103`, `data/abilities.ts:4743-4766`, `sim/battle.ts:2618,2821-2828`, `sim/side.ts:1042` |

## tests/test_confusion.rs

| Function | Sources |
| --- | --- |
| `confusion_ends_on_the_second_to_fifth_attempt`, `fifth_attempt_always_acts_and_clears_the_counter`, `confusion_ends_on_the_second_to_fifth_attempt_in_either_slot` | `data/conditions.ts:173-189` |
| `turns_without_an_attempt_do_not_count`, `turns_without_an_attempt_do_not_count_in_doubles` | `data/conditions.ts:66,96,179,367`, `data/mods/gen1/conditions.ts:70,93,144,278` |
| `lum_berry_cures_confusion_before_the_attempt` | `data/items.ts:3562-3587` |
| `consecutive_protect_can_fail_on_the_attempt_that_ends_confusion` | `data/conditions.ts:179-185`, `data/moves.ts:13966-13976` |
| `confusion_is_checked_before_paralysis`, `confusion_is_checked_before_paralysis_in_either_slot` | `data/conditions.ts:39-45,179-196`, `data/mods/gen1/conditions.ts:36-52,144-165`, `data/mods/gen2/conditions.ts:19-25,130-156`, `data/mods/champions/conditions.ts:2-9` |
| `burn_halves_the_confusion_damage_only_up_to_gen4`, `burn_halves_the_confusion_damage_only_up_to_gen4_in_either_slot` | `sim/battle-actions.ts:1908-1920`, `data/mods/gen4/conditions.ts:65-86`, `data/mods/gen4/scripts.ts:38-41`, `data/mods/gen3/scripts.ts:58-61`, `data/mods/gen2/scripts.ts:35-40` |
| `rest_sleepers_do_not_hit_themselves_without_a_sleep_usable_move`, `rest_sleepers_can_hit_themselves_on_the_waking_turn`, `rest_sleepers_can_hit_themselves_with_sleep_talk_and_snore`, `rest_sleepers_can_hit_themselves_with_sleep_talk_and_snore_in_either_slot` | `data/conditions.ts:66-84,179-182`, `data/moves.ts:16870,17156` |
| `sleep_talk_checks_confusion_on_the_waking_turn`, `sleep_talk_checks_confusion_on_the_waking_turn_in_either_slot` | `data/conditions.ts:66-84,179-182`, `data/moves.ts:16870` |

## tests/test_damage_dealt.rs

| Function | Sources |
| --- | --- |
| `damage_from_the_previous_turn_is_ignored_when_the_foe_switches_or_moves_later` | `data/moves.ts:912-915,2688-2702,2994-3029,6018-6036,11669-11683,11997-12031`, `sim/battle.ts:1737-1744` |
| `a_pivot_pause_keeps_the_damage_but_avalanche_ignores_the_replacement` | `data/moves.ts:912-915,3018-3027,6018-6036` |
| `replacing_a_fainted_pokemon_does_not_clear_the_damage_record` | `sim/battle.ts:3014-3032` |

## tests/test_gen2_gen3_protect.rs

| Function | Sources |
| --- | --- |
| `protect_blocks_move_specific_effects` | `data/mods/gen4/moves.ts:1040-1056`, `data/mods/gen5/moves.ts:76-79,546-549,722-726,985-989`, `data/moves.ts:4801,12744,13141,14707,16004,17470-17490,18479,19880` |
| `protect_does_not_block_trapping_moves` | `data/mods/gen2/moves.ts:352-355,673-676` |
| `move_specific_effects_still_resolve_without_protect` | `data/mods/gen4/moves.ts:1103-1120`, `data/moves.ts:4790-4804,12735-12746,13133-13149,15995-16006,18468-18481,19872-19904` |

## tests/test_protected_moves.rs

| Function | Sources |
| --- | --- |
| `protect_blocks_effects_that_depend_on_the_move_id` | `sim/battle-actions.ts:618-651`, `data/moves.ts:3458,4801,5321,12332,12649,12744,13141,13990,14707,15542,16004,18479,18659,19880` |
| `contact_shields_block_the_move_and_only_punish_the_attacker` | `data/moves.ts:1009-1025,2047-2063,9936-9954,12902-12920,16433-16449,17563-17579`, `data/mods/gen7/moves.ts:496-523` |
| `a_contact_move_that_fails_before_the_shield_is_not_punished`, `damage_from_an_earlier_turn_does_not_let_a_shield_punish_counter`, `a_contact_move_that_reaches_the_shield_is_still_punished` | `sim/battle-actions.ts:554-556,618-662`, `data/moves.ts:2700-2703,3006-3009,17909-17911,18412-18417`, `data/conditions.ts:523-530,601-608` |
| `status_moves_stop_at_spiky_shield_and_baneful_bunker_but_not_at_attack_only_shields` | `sim/battle.ts:1324-1333`, `data/moves.ts:1009,2047,9937,12903,16433,17563` |
| `growl_goes_through_attack_only_shields` | `sim/battle.ts:1324-1333`, `data/moves.ts:2047,9937,12903,16433` |
| `thunder_wave_and_screech_only_stop_at_shields_that_block_status` | `sim/battle.ts:1324-1333`, `data/moves.ts:1009,2047,9937,12903,13990,15851,16433,17563,19598` |
| `effects_that_depend_on_the_move_id_still_resolve_without_protect` | `data/moves.ts:3458,4801,5321,12332,12649,12744,13141,13990,14707,15542,16004,18479,18659,19880` |
| `multi_hit_moves_still_hit_several_times_without_protect` | `sim/battle-actions.ts:920-1010` |
| `spiky_shield_damages_the_attacker_once_per_move` | `sim/battle-actions.ts:618-651`, `data/moves.ts:17563-17579` |
| `a_protected_high_jump_kick_still_crashes` | `data/moves.ts:8904-8919` |
| `every_shield_shares_the_streak_of_protect`, `kings_shield_and_obstruct_fail_when_the_foe_switches` | `data/moves.ts:9922-9927,12888-12893`, `data/conditions.ts:443` |
| `a_crash_move_takes_the_effect_of_the_shield_before_the_crash`, `an_attacker_that_faints_from_spiky_shield_does_not_crash` | `data/moves.ts:1008,2046,9936,12902,16432,17562,8904-8919`, `sim/battle-actions.ts:618-651` |
| `contact_shields_punish_an_ineffective_attack_since_gen7`, `an_ineffective_crash_move_still_crashes_against_a_shield`, `scrappy_and_grounding_let_a_shield_punish_in_every_generation`, `an_ineffective_attack_without_contact_or_without_a_shield_has_no_effect` | `sim/battle-actions.ts:618-662`, `sim/pokemon.ts:2258`, `data/moves.ts:1008,2046,9936,12902,16432,17562` |
| `psychic_terrain_stops_a_priority_move_before_the_shield` | `data/moves.ts:14100-14134,17562` |
| `protect_stops_forced_switches_before_gen6` | `data/mods/gen5/moves.ts:722-726,985-989`, `data/moves.ts:15162-15176,20767-20781` |
| `punching_glove_stops_unseen_fist_from_piercing_protect`, `punching_glove_removes_contact_before_any_ability_reads_it` | `data/items.ts:4964-4982`, `data/abilities.ts:5288-5296`, `data/mods/champions/abilities.ts:126-133` |

## tests/test_gen1_gen2_two_turn_moves.rs

| Function | Sources |
| --- | --- |
| `two_turn_moves_lock_the_user_until_they_hit` | `data/mods/gen1/moves.ts:235-249,329-342,625-638,726-749,761-772`, `data/mods/gen7/moves.ts:233-246`, `data/moves.ts:3588-3631,14785-14810,16629-16683,17228-17263` |

## tests/test_gen1_partial_trapping.rs

| Function | Sources |
| --- | --- |
| `a_hit_locks_the_user_and_cancels_the_action_of_a_slower_target`, `a_faster_target_still_acts_on_the_first_turn_only`, `repeated_uses_never_miss_and_keep_the_damage_and_the_pp`, `the_trap_lasts_two_to_five_uses_with_the_odds_of_showdown` | `data/mods/gen1/conditions.ts:191-274`, `data/mods/gen1/scripts.ts:203-212,794-797` |
| `the_target_can_switch_and_the_user_can_only_repeat_the_move_or_switch`, `a_sleeping_target_keeps_its_moves_and_loses_a_sleep_turn`, `a_charged_move_waits_until_the_trap_ends` | `sim/pokemon.ts:1104-1123`, `sim/side.ts:683-709`, `data/mods/gen1/conditions.ts:70-78,199-203` |
| `normal_trapping_moves_hold_a_ghost_without_damage`, `a_target_out_of_reach_is_not_trapped` | `data/mods/gen1/scripts.ts:389-397,789-792` |
| `a_new_target_needs_another_hit_and_another_pp` | `data/mods/gen1/conditions.ts:242-246`, `data/mods/gen1/scripts.ts:203-212` |
| `a_user_that_leaves_holds_the_target_until_the_end_of_the_turn`, `a_faint_from_residuals_ends_the_trap` | `data/mods/gen1/scripts.ts:163-187`, `sim/side.ts:1156-1192`, `sim/battle.ts:1675-1697,2629` |
| `full_paralysis_and_confusion_break_the_lock` | `data/mods/gen1/conditions.ts:37-50,145-164` |
| `knocking_the_target_out_ends_the_lock` | `data/mods/gen1/conditions.ts:247-251` |
| `a_target_that_cannot_act_still_takes_its_residual_damage` | `data/mods/gen1/scripts.ts:163-187`, `data/mods/gen1/conditions.ts:108-121` |
| `a_trapping_move_that_hits_replaces_the_recharge_turn`, `a_slower_trapping_move_frees_the_foe_that_just_used_hyper_beam` | `data/mods/gen1/moves.ts:930-943` |
| `a_faster_trapping_move_that_misses_makes_the_foe_repeat_hyper_beam` | `data/mods/gen1/moves.ts:930-943`, `sim/side.ts:1187-1194`, `data/mods/gen1/scripts.ts:28-51` |
| `a_new_target_after_the_last_pp_wraps_the_pp_to_63` | `data/mods/gen1/scripts.ts:28-51,203-212` |
| `a_locked_user_repeats_the_move_whatever_the_caller_sends` | `sim/side.ts:683-700` |
| `a_substitute_takes_the_damage_and_does_not_stop_the_trap` | `data/mods/gen1/scripts.ts:712-716`, `data/mods/gen1/moves.ts:848-895` |

## tests/doubles_common/mod.rs

| Function | Sources |
| --- | --- |
| File level | `data/pokedex.ts`, `sim/team-validator.ts:1316`, `data/mods/champions/scripts.ts:24-39`, `data/mods/champions/{formats-data,items,learnsets,moves,scripts}.ts` |
| `nature_modifiers` | `data/moves.ts`, `data/mods/champions/moves.ts` |
| `champions_pp` | `data/mods/champions/scripts.ts:4-8,41-43` |

## tests/test_champions_move_data.rs

| Function | Sources |
| --- | --- |
| `wind_and_slicing_moves_match_showdown` | `wind` and `slicing` flags of `data/moves.ts` and `data/mods/champions/moves.ts:149-152,205-215,256-259,620-624,897-900` |

## tests/test_mega_data.rs

| Function | Sources |
| --- | --- |
| `mega_evolution_data_matches_showdown` | `megaStone` in `data/items.ts`, the Mega entries of `data/pokedex.ts`, `data/mods/gen6/pokedex.ts:18-21` |

## tests/test_doubles_abilities.rs

| Function | Sources |
| --- | --- |
| `test_intimidate_both_foes_and_immunities` | `data/abilities.ts:2194-2213` |
| `test_intimidate_mirror_armor_guard_dog_defiant_competitive` | `data/abilities.ts:1728-1745` |
| `test_intimidate_gen8_immunities_and_rattled` | `data/abilities.ts:2154,3009,3145,3772,4080`, `data/mods/gen7/abilities.ts:34-81` |
| `test_intimidate_adrenaline_orb_blocked_and_clamped` | `data/items.ts:111-134` |
| `test_supersweet_syrup_both_foes` | `data/abilities.ts:4723-4740` |
| `test_trace_uniform_branches_and_notrace` | `data/abilities.ts:5130-5163`, `data/mods/gen4/abilities.ts:555-567` |
| `test_download_sums_both_foes` | `data/abilities.ts:1017-1035`, `data/mods/gen4/abilities.ts:85-102` |
| `test_frisk_is_noop` | `data/abilities.ts:1546-1558` |
| `test_unnerve_and_as_one_both_foes` | `data/abilities.ts:249-296,5270-5287` |
| `test_neutralizing_gas_global_suppression_and_end_restart` | `data/abilities.ts:2906-2970`, `sim/pokemon.ts:879-898` |
| `test_air_lock_cloud_nine_global_weather_suppression` | `data/abilities.ts:90-109,543-562`, `sim/field.ts:106-116` |
| `test_imposter_copies_opposite_foe_and_reverts_on_switch_out` | `data/abilities.ts:2116-2131`, `sim/pokemon.ts:1291-1375` |
| `test_healer_end_of_turn_branches` | `data/abilities.ts:1818-1833`, `data/mods/champions/abilities.ts:58-68` |
| `test_costar_hospitality_curious_medicine` | `data/abilities.ts:698-724` |
| `test_ally_veils_status_boosts_and_volatiles` | `data/abilities.ts:234` |
| `test_commander_activation_cleanup_and_order_up` | `data/abilities.ts:604-644`, `data/conditions.ts:813-848`, `data/mods/champions/moves.ts:708-725` |
| `test_wind_rider_and_wind_power` | `data/abilities.ts:5522-5565` |
| `test_opportunist_copies_positive_boosts_only` | `data/abilities.ts:3042-3088` |
| `swords_dance_copies_foe_boosts_without_a_chain`, `foe_boost_copiers_respect_suppression_and_ignore_stat_resets` | `sim/battle.ts:2049-2118`, `data/abilities.ts:3042-3088`, `data/items.ts:4170-4216` |
| `coaching_and_ally_hit_reactions_copy_to_the_opposing_side` | `data/moves.ts:2593-2620`, `data/abilities.ts:4525-4538`, `data/items.ts:7622-7644` |
| `moxie_and_sticky_web_defiant_copy_actual_boosts` | `data/abilities.ts:901-916,2750-2764`, `data/moves.ts` (`stickyweb`) |
| `residual_speed_boosts_are_accumulated_before_copying` | `data/abilities.ts:3075-3079,4454-4461`, `data/items.ts:4205-4211` |
| `test_dancer_collection_speed_order_and_targeting` | `sim/battle-actions.ts:376-402` |
| `test_receiver_and_power_of_alchemy_copy_fainted_ally` | `data/abilities.ts:3401,3788` |
| `test_symbiosis_transfers_item_to_ally` | `data/abilities.ts:4849-4868` |
| `test_perish_body_ignores_soundproof` | `data/abilities.ts:3228-3239` |
| `test_victory_star_pressure_lightning_rod_damp_strong_weather_and_cotton_down` | `data/abilities.ts:5315`, `data/mods/gen4/abilities.ts:269/488` |
| `test_neutralizing_gas_switch_out_and_second_carrier_and_no_imposter` | `data/abilities.ts:2934-2965` |
| `test_imposter_fails_against_fainted_or_substitute_opposite_foe` | `data/abilities.ts:2116-2131`, `sim/pokemon.ts:1291-1301` |
| `test_pastel_veil_cures_incoming_poisoned_ally` | `data/abilities.ts:3205-3207` |
| `test_cloud_nine_enter_and_exit_syncs_protosynthesis` | `data/abilities.ts:96-103` |
| `test_clear_amulet_blocks_before_mirror_armor` | `data/items.ts:1082`, `data/abilities.ts:2658` |
| `test_leaf_guard_and_shields_down_preserve_normal_immunities` | `data/abilities.ts:2292` |
| `test_imposter_notransform_abilities_stay_suppressed` | `sim/pokemon.ts:883`, `data/abilities.ts:3576` |
| `test_neutralizing_gas_on_any_active_suppresses_clear_body_against_snarl` | `sim/pokemon.ts:889-893` |
| `test_imposter_revert_recalculates_ditto_stats_with_nature` | `sim/pokemon.ts:1291-1375` |
| `test_supreme_overlord_keeps_its_count_when_a_partner_faints_before_it_moves`, `test_supreme_overlord_counts_again_each_time_it_enters` | `data/abilities.ts:4741-4766`, `sim/battle.ts:2618` |
| `test_supreme_overlord_counts_when_the_ability_is_gained` | `data/abilities.ts:4741-4750`, `sim/pokemon.ts:1944-1968`, `sim/battle.ts:1340-1370` |
| `test_supreme_overlord_tricked_ability_shield_does_not_restart_the_count` | `data/moves.ts:19872-19914`, `data/items.ts:2-21`, `data/abilities.ts:4741-4766`, `sim/battle.ts:629`, `sim/pokemon.ts:879-899,1891-1910` |
| `test_supreme_overlord_keeps_its_count_until_neutralizing_gas_leaves` | `data/abilities.ts:2906-2960,4741-4766`, `sim/pokemon.ts:879-899` |
| `reactions_to_a_hit_act_on_the_knockout_hit` | `data/abilities.ts:78-89,725-741,1746-1770,2141-2153,2225-2236,2388-2402,2780-2794,3228-3239,3939-3950,3989-3997,4120-4128,5116-5129`, `sim/battle-actions.ts:1182-1190` |
| `knockout_reactions_respect_suppression_and_blockers` | `data/abilities.ts:811-828,2466-2477,2690-2701,2780-2794`, `data/items.ts:2-21`, `sim/pokemon.ts:879-899` |
| `mummy_on_the_knockout_hit_replaces_the_ability_before_it_triggers` | `data/abilities.ts:2780-2794` |
| `knockout_reactions_reach_the_second_slot_and_allies` | `data/abilities.ts:725-741,3939-3950` |
| `knockout_reactions_follow_every_hit_of_a_multi_hit_move` | `data/abilities.ts:2141-2153,3939-3950`, `data/moves.ts:1150-1168,3936-3950` |
| `double_knockout_by_a_reaction_awards_the_winner_of_each_generation` | `sim/battle.ts:2211-2224,2677-2683`, `data/mods/gen6/abilities.ts:9-16,24-31,79-86` |
| `test_special_order_raises_special_attack_after_mega_evolution_and_entry` | `data/abilities.ts:4467-4476`, `sim/pokemon.ts:1505-1512` |
| `test_greninja_bond_can_mega_evolve_in_either_doubles_slot` | `data/items.ts:2637-2645` |

## tests/test_doubles_ally_effects.rs

| Test | Source |
| --- | --- |
| `ally_drag_entry_uses_real_foes_and_reverses_every_branch` | `sim/battle-actions.ts:216-228,1413-1428`, `sim/battle.ts:2883-2887`, `data/abilities.ts:1017-1029,2194-2207`, `data/items.ts:4170-4187,7684-7724` |
| `ally_drag_screen_cleaner_clears_all_screens_on_both_sides` | `data/abilities.ts:4100-4113` |
| `ally_hazards_use_the_real_foe_side_and_layer_limits` | `data/abilities.ts:5116-5124`, `data/moves.ts:2223-2246,18076-18099` |
| `ally_resist_berries_check_only_real_foes_for_unnerve` | `data/abilities.ts:5270-5287`, `data/items.ts:5716-5738` |
| `allied_stat_drops_do_not_trigger_defiant_or_competitive` | `data/abilities.ts:645-659,901-915` |

## tests/test_doubles_bugfix.rs

| Function | Sources |
| --- | --- |
| `cotton_down_audit_turn_and_mcts_respect_the_speed_floor` | `data/abilities.ts:725`, `sim/battle.ts:2054` |
| `cotton_down_on_ally_hits_lowers_each_other_slot_once_per_hit` | `data/abilities.ts:725`, `sim/battle.ts:2054` |
| `defog_against_ally_clears_reflect_once` | `data/moves.ts:3450-3475` |
| `validation_rejects_multiple_perish_stages_in_either_slot` | `data/moves.ts:13238-13271` |

## tests/test_doubles_damage.rs

| Function | Sources |
| --- | --- |
| `test_spread_modifier_gen_order_and_singles_absence` | `sim/battle-actions.ts:1791`, `data/mods/gen4/scripts.ts:47`, `sim/battle-actions.ts:1789-1795`, `data/mods/gen4/scripts.ts:47-61` |
| `test_earthquake_turn_applies_spread_only_with_multiple_recipients` | `data/moves.ts:4396`, `sim/battle-actions.ts:617,1791`, `data/mods/gen4/scripts.ts:47` |
| `test_earthquake_on_ally_observes_foe_sword_of_ruin` | `data/abilities.ts:4831-4842` |
| `test_earthquake_on_levitate_ally_observes_foe_neutralizing_gas` | `data/abilities.ts:2906`, `sim/pokemon.ts:879`, `data/abilities.ts:2312` |
| `test_dark_move_on_ally_observes_foe_dark_aura_and_aura_break` | `data/abilities.ts:836-851` |
| `test_surf_on_ally_observes_foe_air_lock` | `data/abilities.ts:90`, `sim/field.ts:102` |
| `test_doubles_screens_by_generation_no_stack_crit_infiltrator_and_singles` | `data/moves.ts:851,10340,14865`, `data/mods/gen5/moves.ts:502,703`, `data/mods/gen4/moves.ts:745,1126` |
| `test_doubles_screens_apply_to_ally_hit_with_round_trip` | `data/moves.ts:14866` |
| `test_helping_hand_boosts_bp_by_1_5x_in_doubles` | `data/moves.ts:8602-8606` |
| `test_friend_guard_protects_partner_only_and_respects_mold_breaker_and_ngas` | `data/abilities.ts:1534-1545` |
| `test_battery_boosts_partner_special_only_not_self` | `data/abilities.ts:342-354` |
| `test_power_spot_boosts_partner_physical_and_special_not_self` | `data/abilities.ts:3413-3425` |
| `test_steely_spirit_self_partner_and_double_stacking` | `data/abilities.ts:4600-4612` |
| `test_plus_minus_gen4_opposite_only_vs_gen5_plus_any` | `data/abilities.ts:2644,3318`, `data/mods/gen4/abilities.ts:294,355` |
| `test_flower_gift_in_sun_species_rule_cloud_nine_and_mold_breaker` | `data/abilities.ts:1383-1419`, `data/mods/gen4/abilities.ts:155-169` |
| `test_fairy_dark_aura_and_aura_break_field_wide_and_mold_breaker` | `data/abilities.ts:297,836,1267`, `data/mods/gen7/abilities.ts:26-33` |
| `test_ruin_abilities_field_wide_self_immunity_no_stack_and_psyshock` | `data/abilities.ts:384,4831,4884,5297` |
| `test_cloud_nine_and_air_lock_in_slot_1_suppress_weather_damage` | `sim/field.ts:106-116` |
| `test_telepathy_blocks_ally_damaging_moves_only` | `data/abilities.ts:4943-4954` |
| `test_priority_blockers_protect_ally_and_exempt_foeside_and_weather` | `data/abilities.ts:215-233,864-882,3717-3735` |
| `magic_bounce_in_slot_1_reflects_side_hazards` | `data/abilities.ts:2438-2465` |
| `test_gen4_life_orb_truncates_13_over_10` | `data/mods/gen4/items.ts:253`, `data/mods/gen4/scripts.ts:64` |
| `test_ate_and_sheer_force_in_4096_chain_and_no_double_application` | `data/abilities.ts:69,1049,1610,3309,3825` |
| `test_before_move_and_calculate_damage_no_double_application` | `sim/battle-actions.ts:568-586`, `sim/pokemon.ts:880-893` |
| `test_champions_unseen_fist_and_piercing_drill_bypass_protect_only` | `data/mods/champions/abilities.ts:86,126`, `data/mods/champions/scripts.ts:471-478` |
| `test_toxic_boost_champions_2x_vs_standard_1_5x` | `data/mods/champions/abilities.ts:118-125`, `data/abilities.ts:5090` |
| `test_smogon_calc_comparison_24_champions_scenarios` | `data/mods/champions/scripts.ts:469-478`, Smogon calc `util.ts:556-557` |
| `test_smogon_calc_comparison_26_gen9_scenarios` | `data/abilities.ts:4600`, Smogon calc `gen789.ts:1434`, `data/abilities.ts:3414`, `data/abilities.ts:1272`, `data/moves.ts:8602`, Smogon calc `gen789.ts:1136,1193,1220`, `data/abilities.ts:1541`, Smogon calc `gen789.ts:1777`, `data/abilities.ts:305,1279`, Smogon calc `gen789.ts:1187` |
| `test_smogon_calc_comparison_gen4_scenarios` | `data/mods/gen4/scripts.ts:44-64`, `data/mods/gen4/items.ts:253` |
| `test_smogon_calc_comparison_gen5_scenarios` | `data/mods/gen5/moves.ts:502,703` |
| `test_smogon_calc_comparison_gen7_scenarios` | `data/mods/gen7/abilities.ts:30-33`, Smogon calc `gen789.ts:1187` |

## tests/test_doubles_darts.rs

| Function | Sources |
| --- | --- |
| `dragon_darts_hits_each_foe_once_without_the_spread_modifier` | `sim/pokemon.ts:778-788`, `sim/battle-actions.ts:617,959-1013`, `data/moves.ts:4124` |
| `dragon_darts_second_hit_reaches_the_partner_after_a_ko` | `sim/battle-actions.ts:959-1013` |
| `dragon_darts_skips_an_immune_or_semi_invulnerable_target` | `sim/battle-actions.ts:673,721-729`, `sim/battle-actions.ts:687-707` |
| `dragon_darts_against_protect_hits_the_unprotected_foe_twice` | `data/moves.ts:13988-13995`, `sim/battle-actions.ts:673` |
| `dragon_darts_miss_on_one_foe_sends_both_hits_to_the_other` | `sim/battle-actions.ts:756-818` |
| `dragon_darts_hits_a_lone_target_twice` | `sim/pokemon.ts:778-783` |
| `dragon_darts_follows_follow_me_but_splits_from_a_spotlight` | `data/moves.ts:6068-6072`, `data/moves.ts:17791-17795` |
| `dragon_tail_replaces_the_hit_slot_with_either_reserve` | `sim/battle-actions.ts:1413-1428`, `sim/battle.ts:2884-2887`, `sim/battle-actions.ts:216-217` |
| `dragon_tail_does_not_drag_suction_cups_or_ingrain` | `data/abilities.ts:4704-4708`, `data/moves.ts:9636-9639` |
| `roar_drags_the_chosen_foe_slot` | `data/moves.ts:15162-15176`, `sim/battle-actions.ts:1413-1428` |
| `protect_stops_roar_and_whirlwind_in_every_foe_slot_before_gen6` | `data/mods/gen5/moves.ts:722-726,985-989`, `data/moves.ts:15162-15176,20767-20781` |

## tests/test_doubles_entry_eot.rs

| Function | Sources |
| --- | --- |
| `ability_switch_after_the_turn_does_not_pass_the_protect_streak_on`, `eject_pack_after_the_turn_does_not_pass_the_protect_streak_on`, `switches_during_the_turn_still_reset_the_protect_streak_at_its_end` | `data/conditions.ts:443-466`, `sim/battle-actions.ts:134`, `data/abilities.ts:1250-1266`, `data/items.ts:1717-1760` |
| `preview_trace_branches_over_both_leads` | `sim/battle-actions.ts:230-244`, `sim/battle.ts:2758-2771` |
| `waiting_trace_copies_an_eligible_switch_in_ability` | `data/abilities.ts:5130-5163`, `data/mods/gen4/abilities.ts:555-567`, `sim/battle.ts:2943-2944` |
| `entering_trace_copies_an_ability_that_a_foe_copies_on_the_same_entry` | `data/abilities.ts:5144-5156`, `sim/battle.ts:2943-2944` |
| `trace_copies_on_a_forced_entry` | `data/abilities.ts:5144-5156`, `sim/battle-actions.ts:208-228` |
| `trace_users_on_both_sides_copy_after_a_forced_entry` | `data/abilities.ts:5144-5156`, `sim/battle-actions.ts:208-212`, `sim/battle.ts:2943-2944` |
| `waiting_trace_users_copy_in_speed_order_and_split_ties` | `sim/battle.ts:480-486`, `sim/pokemon.ts:577-579,662-670` |
| `waiting_trace_splits_over_two_copyable_entrants` | `data/abilities.ts:5150-5157` |
| `waiting_trace_without_a_copy_does_not_repeat_pastel_veil` | `data/abilities.ts:3191-3207,5147-5153` |
| `entering_imposter_that_copies_trace_copies_an_ability` | `sim/pokemon.ts:1373`, `data/abilities.ts:5131-5146` |
| `mega_trace_copies_and_starts_either_foe_ability` | `sim/battle-actions.ts:1956-1978`, `sim/pokemon.ts:1505-1512`, `data/abilities.ts:2194-2224,5130-5157` |
| `skill_swap_starts_trace_in_the_recipients_real_slot`, `skill_swap_starts_the_ability_copied_by_trace_before_the_users_new_ability` | `sim/battle.ts:1335-1368`, `data/abilities.ts:5130-5157` |
| `trace_restarts_when_neutralizing_gas_faints_switches_or_loses_its_ability`, `trace_restarts_before_the_neutralizing_gas_replacement_enters`, `trace_restart_respects_another_gas_carrier_and_ability_shield` | `data/abilities.ts:2934-2965,5130-5157`, `sim/pokemon.ts:1950-1973` |
| `waiting_trace_copies_a_foe_that_faints_to_entry_hazards_from_gen5` | `data/abilities.ts:5144-5156`, `sim/battle.ts:2943-2944,2989-2990` |
| `simultaneous_replacements_install_both_before_weather` | `sim/battle-actions.ts:230-244`, `data/abilities.ts:1078,1088` |
| `switch_in_weather_does_not_reorder_mega_evolutions` | `sim/battle.ts:2993-3002`, `sim/battle-queue.ts:183-189` |
| `gen4_weather_priority_overrides_intimidate_speed` | `data/mods/gen4/abilities.ts:103,234` |
| `unchanged_terrain_only_activates_the_entrants_seed`, `terrain_seeds_react_to_each_simultaneous_entry_ability` | `sim/field.ts:130-156`, `data/abilities.ts:1179-1184,1708-1713,3581-3586`, `data/items.ts:1811-1828,2607-2624,4929-4946` |
| `terrain_seed_reacts_when_neutralizing_gas_switches_out`, `terrain_seeds_react_to_each_surge_when_neutralizing_gas_faints_on_entry` | `sim/battle-actions.ts:120-134`, `sim/battle.ts:2611-2623`, `data/abilities.ts:2934-2965,3042-3059`, `data/moves.ts:17830-17841`, `sim/field.ts:130-156`, `data/items.ts:1811-1828,2607-2624` |
| `terrain_started_by_a_copied_surge_keeps_its_first_turn` | `sim/battle.ts:499-567`, `data/abilities.ts:3401-3408,3788-3795`, `data/conditions.ts:123-137`, `data/moves.ts:4551,7726,12208,14149` |
| File level | `data/abilities.ts:1708-1718`, `data/items.ts:2607-2627`, `data/abilities.ts:1250-1266`, `sim/battle.ts:2945-2952`, `data/mods/champions/abilities.ts:26-34` |
| `booster_energy_boost_survives_sun_expiration_after_reload` | `data/items.ts:634-659`, `data/abilities.ts:3514-3558` |
| `two_replacements_use_distinct_reserves_and_both_take_hazards` | `sim/side.ts:1345`, `data/moves.ts:17507,17821,17942` |
| `healer_in_slot_one_cures_before_poison_damage` | `data/abilities.ts:1818-1828`, `data/mods/champions/abilities.ts:58-68` |
| `speed_boost_skips_the_turn_its_holder_switches_in_and_opportunist_copies_nothing`, `speed_boost_skips_a_holder_that_enters_through_a_pivot_or_a_drag`, `a_newly_switched_holder_is_remembered_while_the_turn_is_paused`, `speed_boost_acts_on_a_doubles_replacement_at_the_end_of_its_first_full_turn` | `data/abilities.ts:4454-4461`, `sim/battle-actions.ts:157`, `sim/battle.ts:1799` |
| `wish_and_last_turn_grassy_terrain_heal_both_positions` | `data/moves.ts:20946-20964` |
| `mega_evolution_terrain_activates_both_sides_seeds_before_moves` | `data/items.ts:1811-1830`, `data/abilities.ts:5247-5264`, `sim/battle.ts:2995-3002` |
| `terrain_set_on_entry_activates_the_existing_partners_seed` | `data/items.ts:2607-2627`, `sim/field.ts:130-156`, `data/abilities.ts:5247-5264` |
| `ally_knock_off_triggers_unburden_only_without_neutralizing_gas` | `data/moves.ts:9966-9986`, `data/abilities.ts:5247-5264`, `sim/pokemon.ts:879-897` |
| `terrain_seed_is_consumed_at_max_defense_and_triggers_unburden` | `data/items.ts:1811-1830`, `sim/pokemon.ts:1833-1866`, `data/abilities.ts:5247-5264` |
| `leech_seed_follows_the_original_sources_slot` | `data/moves.ts:10216-10248` |
| `last_perish_faint_wins_using_the_expiring_trick_room` | `data/moves.ts:13266-13277`, `sim/battle.ts:2677-2688` |
| `terminal_poison_damage_skips_later_burn_damage` | `sim/battle.ts:576-585` |
| `bad_dreams_damages_both_and_faint_runs_receiver` | `data/abilities.ts:321-334` |
| `future_sight_hits_the_replacement_in_the_targeted_slot` | `data/conditions.ts:395-451`, `data/moves.ts:6397-6432` |
| `future_strikes_use_the_caster_only_while_it_is_active`, `a_future_strike_fails_on_its_own_caster` | `data/conditions.ts:400-425`, `sim/pokemon.ts:879-920` |
| `future_sight_applies_the_modifiers_of_both_pokemon`, `future_sight_misses_a_commanding_tatsugiri` | `data/conditions.ts:400-425`, `sim/battle-actions.ts:680-690` |
| `ruin_of_the_replacement_does_not_stack_on_future_sight`, `neutralizing_gas_of_the_replacement_suppresses_friend_guard_for_future_sight` | `data/abilities.ts:384-399,5297-5312`, `sim/pokemon.ts:879-897` |
| `a_fainted_caster_strikes_without_its_tera_type`, `a_fainted_mega_strikes_with_its_base_special_attack`, `a_fainted_transformed_caster_strikes_with_its_original_special_attack` | `data/conditions.ts:400-425`, `sim/battle.ts:2624-2640` |
| `healing_wish_only_heals_the_replacement_in_its_slot` | `data/moves.ts:8354-8385`, `sim/battle.ts:2923-2941` |
| `healing_wish_keeps_the_user_alive_without_reserves` | `data/moves.ts:8363-8369` |
| `moody_raises_and_lowers_different_stats_and_opportunist_only_copies_raise` | `data/abilities.ts:2702-2730`, `data/mods/gen7/abilities.ts:39-68` |
| `explosion_users_lose_the_last_double_ko_in_modern_generations` | `sim/battle.ts:2677-2688`, `sim/battle-actions.ts:568-585` |
| `harvest_recovers_consumed_berry_between_turns` | `data/abilities.ts:1801-1813` |
| `tied_last_perish_faints_have_equal_win_probabilities` | `sim/battle.ts:2578-2688`, `data/moves.ts:13272` |
| `residual_items_status_and_speed_boost_are_ordered_per_position` | `data/items.ts:2161,3358,6375`, `data/abilities.ts:4454-4464` |
| `faster_position_takes_its_whole_recovery_order_before_the_slower_one` | `sim/battle.ts:419-425`, `data/moves.ts:7717-7718`, `data/abilities.ts:1927-1928`, `data/items.ts:550-551,3358-3359` |
| `faster_orb_acts_before_the_slower_speed_boost_and_bad_dreams` | `sim/battle.ts:419-425`, `data/abilities.ts:321-322,4455-4456`, `data/items.ts:2161-2162` |
| `a_berry_is_eaten_after_the_bad_dreams_of_a_slower_position` | `sim/battle.ts:2943-2944`, `data/items.ts:5778-5782` |
| `salt_cure_and_syrup_bomb_tick_in_the_target_slots` | `data/moves.ts:15646-15662,18768-18798` |
| `leaving_source_clears_octolock_and_syrup_bomb` | `data/moves.ts:12979-12995` |
| `ally_switch_leaves_position_effects_in_place` | `sim/battle.ts:1621-1638`, `data/moves.ts:6397-6432`, `data/abilities.ts:1801-1813` |
| `heavy_duty_boots_still_absorb_toxic_spikes` | `data/moves.ts:19777-19782` |
| `double_ko_is_terminal_in_every_generation` | `sim/battle.ts:2677-2681` |
| `residual_speed_ties_branch_only_when_observable` | `sim/battle.ts:499-585` |
| `preview_drop_of_a_damaged_reserve_is_reversible` | `sim/side.ts:1042`, `sim/battle.ts:2741-2743` |
| `costar_copies_the_opportunist_boost_only_on_a_later_entry` | `data/abilities.ts:698-719,1017-1034,3042-3058`, `sim/battle-actions.ts:228-240` |

## tests/test_doubles_helpers.rs

| Function | Sources |
| --- | --- |
| `test_partner_helpers_alive_fainted_and_absent` | `sim/pokemon.ts:741` |
| `test_partner_and_active_at_after_swap_slots_round_trip` | `sim/pokemon.ts:741`, `sim/pokemon.ts:791` |
| `test_live_active_positions_order_and_active_at` | `sim/battle.ts:1389` |
| `test_choice_default_spread_hit_is_false` | `sim/battle-actions.ts:617` |

## tests/test_doubles_int2.rs

| Function | Sources |
| --- | --- |
| `double_ko_is_terminal_for_search_in_every_generation` | `sim/battle.ts:2677-2681` |
| File level | `data/moves.ts:4959-4967` |
| `helping_hand_succeeds_on_an_ally_that_just_switched_in` | `data/moves.ts:8589-8590` |
| `skill_swap_on_an_ally_starts_the_new_abilities_in_a_full_turn` | `data/moves.ts:16594` |
| `perish_song_reads_effective_soundproof_and_misses_semi_invulnerable_targets` | `data/moves.ts:13247-13262`, `data/abilities.ts:4437-4443` |
| `round_promotes_the_queued_round_and_doubles_its_power` | `data/moves.ts:15506-15524`, `sim/battle-queue.ts:282` |
| `fake_out_priority_is_plus_one_only_in_gen4` | `data/mods/gen4/moves.ts:446-449` |
| `quick_claw_moves_its_holder_first_a_fifth_of_the_time` | `data/items.ts:5015-5024`, `sim/battle-queue.ts:249` |
| `safety_goggles_ignore_rage_powder_and_block_powder_moves` | `data/moves.ts:14603`, `data/items.ts:5484-5498` |
| `eject_button_and_red_card_act_after_the_hit` | `data/items.ts:1692-1716` |
| `eject_pack_switches_after_own_and_spread_drops_but_not_parting_shot` | `data/items.ts:1717-1762`, `data/moves.ts:2574` |
| `eject_pack_reacts_to_intimidate_on_switch_and_replacement` | `data/items.ts:1733-1738`, `data/abilities.ts:2194` |
| `eject_pack_switches_after_a_residual_syrup_bomb_drop` | `data/items.ts:1749-1754`, `data/moves.ts:18768-18798` |
| `taunt_counter_follows_its_pokemon_through_ally_switch_and_switches` | `data/moves.ts:18981` |
| `covert_cloak_keeps_the_users_secondaries` | `data/items.ts:1213-1222`, `data/moves.ts:5593` |
| `sitrus_berry_heals_right_after_the_hit` | `sim/battle-actions.ts:1066`, `data/items.ts:5770` |
| `weakness_policy_consumption_triggers_symbiosis` | `data/items.ts:7622`, `data/abilities.ts:4849` |
| `safety_goggles_block_sandstorm_damage` | `data/items.ts:5484-5492` |
| `room_service_reacts_to_trick_room_and_to_entry_under_it` | `data/items.ts:5336-5353`, `data/moves.ts:19947` |
| `terrain_seed_reacts_to_a_terrain_move_mid_turn` | `data/items.ts:4941-4945`, `data/moves.ts` |
| `booster_energy_waits_for_a_slower_partners_sun_in_a_batched_entry` | `data/items.ts:634-661` |
| `role_play_and_skill_swap_bypass_substitute` | `data/moves.ts:15328`, `data/moves.ts` |
| `extreme_speed_priority_is_plus_one_only_in_gen4` | `data/mods/gen4/moves.ts:442-445` |
| `unused_helping_hand_ends_with_the_turn` | `data/moves.ts:8593` |
| `a_flinched_fake_out_user_cannot_fake_out_next_turn` | `sim/battle-actions.ts:274`, `data/moves.ts:5103` |
| `flinch_consumes_the_singles_first_action_without_recording_a_move`, `switching_out_restores_the_first_action_on_reentry`, `other_first_turn_interruptions_still_prevent_fake_out` | `sim/battle-actions.ts:158,274,311-324,348`, `data/moves.ts:3662-3668,4730-4752,5103,5489`, `data/mods/gen3/moves.ts:201-211,251-270`, `data/mods/champions/moves.ts:329-336,361-368` |
| `champions_disables_fake_out_after_the_first_action` | `data/mods/champions/moves.ts:329-336,361-368` |
| `emergency_exit_only_triggers_if_the_holder_stays_below_half` | `data/abilities.ts:1252`, `sim/battle-actions.ts:1066-1077` |
| `champions_stalwart_hits_through_substitute` | `data/mods/champions/abilities.ts:110-117` |
| `leech_seed_bypasses_powder_protection_but_not_grass` | `data/moves.ts:10209-10243` |
| `armor_cannon_lowers_only_the_users_defenses_against_either_side`, `armor_cannon_keeps_the_users_defenses_when_it_is_blocked_or_misses` | `data/moves.ts:524-541` |
| `spore_and_sleep_powder_stay_blocked_by_overcoat_and_safety_goggles` | `data/abilities.ts:3109-3124`, `data/items.ts:5484-5501` |
| `drain_punch_heals_from_damage_to_substitute` | `data/moves.ts:18372`, `data/abilities.ts:2403`, `data/mods/gen4/moves.ts:1335`, `data/mods/gen5/moves.ts:878` |
| `scrappy_and_minds_eye_hit_ghosts_in_doubles` | `data/abilities.ts:2620,4080`, `sim/pokemon.ts:2258-2266` |

## tests/test_champions_items.rs

| Test | Sources |
| --- | --- |
| `all_champions_items_round_trip_through_state_text` | `data/mods/champions/items.ts`, `sim/dex-items.ts` |
| `duration_items_extend_the_users_moves_and_respect_suppression`, `second_slot_uses_its_own_item_even_with_a_klutz_suppressor` | `data/moves.ts:846,4517,10335,14860`, `data/conditions.ts:485,555,637,675,705`, `sim/pokemon.ts:879-907,1917-1924` |
| `entry_abilities_use_the_holders_duration_item` | `data/abilities.ts:1077-1083`, `data/conditions.ts:480-489,500-503`, `sim/field.ts:46-87` |
| `scope_lens_changes_crit_branches_and_stacks_with_high_crit_moves` | `data/items.ts:5580-5590`, `sim/battle-actions.ts:1680-1704`, `sim/pokemon.ts:900-907` |

## tests/test_doubles_items.rs

| Function | Sources |
| --- | --- |
| `eject_button_precedes_red_card_and_preserves_a_champions_pivot` | `data/items.ts:1692-1715,5172-5193`, `data/mods/champions/items.ts:246-261` |
| `two_eject_buttons_use_event_speed_and_branch_on_ties` | `sim/battle.ts:805-812,967-1030`, `data/items.ts:1692-1715` |
| `red_card_consumes_against_suction_cups_but_not_without_a_bench` | `data/items.ts:5172-5193`, `data/abilities.ts:4705-4711` |
| `eject_pack_observes_both_intimidate_drops_and_respects_parting_shot` | `data/items.ts:1717-1770`, `data/abilities.ts:2194-2213` |
| `white_herb_restores_its_slot_and_intimidate_uses_one_orb` | `data/items.ts:7705-7720`, `data/abilities.ts:2194-2213` |
| File level | `data/items.ts:1076-1096`, `data/abilities.ts:2194-2213`, `data/items.ts:4170-4219`, `sim/battle.ts:982-999`, `data/items.ts:634-661`, `data/abilities.ts:3514-3566,3651-3707`, `data/items.ts:2-21`, `sim/pokemon.ts:880-906`, `sim/battle.ts:1335-1350` |
| `mental_herb_clears_supported_volatiles_and_durations` | `data/items.ts:3909-3945`, `data/mods/gen4/items.ts:303-319` |
| `spread_weakness_policy_applies_to_the_ally_and_both_foes` | `data/items.ts:7622-7639`, `sim/battle.ts:805-807` |
| `white_herb_checks_the_second_foe_after_a_spread_move` | `data/items.ts:7684-7738`, `sim/battle-actions.ts:1068-1076` |
| `room_service_on_active_trick_room_affects_both_sides` | `data/items.ts:5336-5359`, `data/moves.ts:19947-19980` |
| `goggles_protect_the_holder_and_cloak_filters_only_target_secondaries` | `data/items.ts:5484-5501,1213-1225`, `data/moves.ts:14603-14626` |
| `pads_and_glove_prevent_contact_recoil_for_eligible_attacks` | `sim/battle.ts:1313-1325`, `data/items.ts:4880-4889,4964-4980` |
| `partner_unnerve_blocks_both_berries_and_symbiosis_transfers_after_lum` | `data/items.ts:3557-3574,5770-5791`, `data/abilities.ts:4849-4867` |
| `quick_claw_and_custap_respect_fractional_priority_and_gen4_queue_rules` | `sim/battle-queue.ts:249`, `data/items.ts:1247-1272,5015-5032`, `data/mods/gen4/items.ts:73-101,364-391`, `data/items.ts:1259,5019` |

## tests/test_doubles_k2.rs

| Function | Sources |
| --- | --- |
| `follow_me_deflects_an_enemy_move_and_spotlight_has_precedence` | `data/moves.ts:6045,17770`, `sim/battle.ts:428` |
| `rage_powder_respects_grass_and_overcoat_since_gen6` | `data/moves.ts:14603`, `data/mods/gen5/moves.ts:685` |
| `typed_redirection_includes_allies_and_gen4_only_redirects` | `data/abilities.ts:2344,4647`, `data/mods/gen4/abilities.ts:269,488` |
| `trick_room_reverses_redirector_speed_order` | `sim/battle.ts:427-433,1011`, `sim/pokemon.ts:577,659`, `data/mods/champions/scripts.ts:218`, `data/mods/gen4/scripts.ts:6` |
| `equal_speed_redirectors_share_probability` | `sim/battle.ts:428-433` |
| `stalwart_propeller_tail_and_snipe_shot_bypass_follow_me` | `sim/battle.ts:2470-2487`, `data/moves.ts:17142`, `data/abilities.ts:3487,4514` |
| `wide_guard_blocks_ally_spread_and_rolls_only_in_gen5` | `data/moves.ts:20815`, `data/mods/gen5/moves.ts:990` |
| `quick_guard_sees_prankster_after_gen5_and_blocks_quick_attack` | `data/moves.ts:14494`, `data/mods/gen5/moves.ts:655` |
| `crafty_shield_blocks_status_and_mat_block_requires_the_first_action` | `data/moves.ts:3146,10990` |
| `protect_family_shares_per_slot_stall_and_a_failed_roll_spends_pp` | `data/conditions.ts:443`, `data/mods/gen4/conditions.ts:138`, `data/mods/gen5/conditions.ts:24` |
| `protect_counts_a_recharging_ally_as_pending` | `sim/battle-queue.ts:315`, `sim/pokemon.ts:988`, `data/moves.ts:4823,13978,14505,20826` |
| `slot_shields_use_the_correct_status_filter_and_contact_effect` | `data/moves.ts:985,2023,9912,12878,16409,17539`, `data/mods/gen7/moves.ts:496` |
| `slot_shields_only_punish_contact_moves_that_reach_them` | `sim/battle-actions.ts:554-556,618-662`, `data/moves.ts:17909-17911`, `data/conditions.ts:523-530,601-608` |
| `an_older_text_that_holds_protect_for_obstruct_still_lowers_defense` | `data/moves.ts:12902-12920` |
| `a_crash_move_takes_the_effect_of_the_shield_before_the_crash_in_doubles` | `data/moves.ts:1008,2046,8904-8919,9936,12902,16432,17562`, `data/mods/gen7/moves.ts:496` |
| `a_protected_target_keeps_the_field_effects` | `sim/battle-actions.ts:618-651`, `data/moves.ts:3458-3485,12332,13990,14707-14722` |
| `crafty_shield_stops_defog` | `data/moves.ts:3146,3458` |
| `feint_breaks_a_slot_shield_and_the_enemy_side_guard` | `sim/battle-actions.ts:821-845`, `data/mods/gen4/moves.ts:450` |
| `guard_bypass_does_not_remove_protect_for_the_next_attacker` | `data/mods/champions/abilities.ts:86,126`, `data/mods/champions/scripts.ts:471-478` |
| `ally_only_boost_fails_when_ally_switch_moves_the_user_into_the_target` | `sim/battle.ts:2489-2496`, `data/moves.ts:137,302,591,2593` |
| `ally_switch_moves_actors_and_attack_targets_but_leaves_wish_in_place` | `data/moves.ts:302`, `sim/battle.ts:1621` |
| `ally_switch_streak_follows_the_user_and_resets_after_a_failed_roll` | `data/moves.ts:330-346` |
| `after_you_and_quash_change_the_order_of_pending_actions` | `data/moves.ts:195,14459` |
| `multiple_quashed_actions_follow_the_generation_queue_order` | `data/mods/gen7/moves.ts:750-766`, `data/moves.ts:14459-14477` |
| File level | `data/moves.ts:9646`, `sim/battle-queue.ts:282`, `data/moves.ts:9653-9676`, `sim/pokemon.ts:925-935`, `data/items.ts:1256-1268`, `data/abilities.ts:4849-4870`, `data/moves.ts:14113-14157`, `data/items.ts:1247`, `sim/battle-actions.ts:376-402`, `data/abilities.ts:829`, `sim/battle-actions.ts:505-535`, `data/abilities.ts:4647-4667`, `data/moves.ts:20815`, `data/mods/gen6/moves.ts:168`, `data/moves.ts:18698` |
| `quick_draw_branches_at_thirty_percent_and_preempts_custap_on_activation` | `data/abilities.ts:3736`, `data/items.ts:1247` |
| `custap_uses_fractional_priority_and_respects_unnerve_in_the_other_slot` | `sim/battle-queue.ts:249`, `data/items.ts:1247-1268` |
| `commander_removes_tatsugiri_from_actions_and_champions_spread_scaling` | `data/abilities.ts:604`, `data/conditions.ts:813`, `data/mods/champions/scripts.ts:44-132`, `data/mods/champions/moves.ts:708` |
| `telepathy_uses_real_foe_gas_and_pressure_counts_redirected_recipients` | `data/abilities.ts:4943`, `sim/pokemon.ts:867-874` |
| `spread_bypasses_position_redirection_and_finishes_canonical` | `data/moves.ts:6045`, `data/abilities.ts:2344`, `sim/pokemon.ts:812-874` |
| `feint_clears_an_ally_shield_in_gen5_and_its_side_guard_from_gen6` | `sim/battle-actions.ts:821-845` |
| `quick_guard_does_not_block_quick_draw_or_custap_on_a_zero_priority_move` | `data/moves.ts:14494`, `data/abilities.ts:3736` |
| `snipe_shot_tracks_its_original_occupant_through_ally_switch` | `sim/battle.ts:2470-2487`, `data/moves.ts:17142` |
| `tidy_up_clears_substitutes_in_all_four_positions` | `data/moves.ts:19632-19643` |
| `legacy_cotton_spore_and_poison_gas_select_one_foe` | `data/mods/gen4/moves.ts:248,1031-1035`, `data/mods/gen5/moves.ts:153-157,625`, `data/moves.ts:2973-2985,13485-13495` |

## tests/test_doubles_kernel.rs

| Function | Sources |
| --- | --- |
| `surf_visits_ally_then_foes_spends_pp_once_and_keeps_protected_targets_in_spread` | `sim/pokemon.ts:812-874`, `sim/battle-actions.ts:535-552,617` |
| `earthquake_hits_the_ally_and_both_foes_in_order` | `sim/battle-actions.ts:616-652`, `data/moves.ts:4396` |
| `rock_slide_rolls_accuracy_and_flinch_independently_per_foe` | `sim/battle-actions.ts:756-818,1396-1411`, `data/moves.ts:15244`, `data/mods/champions/moves.ts:836` |
| `spread_branches_combine_each_foes_average_and_critical_damage` | `sim/battle-actions.ts:1681-1705,1806-1813` |
| `earthquake_and_rock_slide_bound_damage_branches` | `sim/battle-actions.ts:616-652,1681-1705`, `data/moves.ts:15244` |
| `contact_events_follow_recipient_damage_and_life_orb_is_paid_once` | `sim/battle-actions.ts:1120-1193`, `data/abilities.ts:2225,3939,4203`, `data/items.ts:5321`, `data/mods/champions/scripts.ts:486-595` |
| `discharge_can_paralyze_any_subset_of_three_recipients` | `data/moves.ts:3736`, `sim/battle-actions.ts:1396-1411` |
| `explosion_without_recipients_checks_the_generation_and_damp` | `sim/battle-actions.ts:554-586`, `data/abilities.ts:811` |
| `explosion_checks_effective_damp_once_before_the_hits` | `data/abilities.ts:811`, `sim/pokemon.ts:880-893` |
| `gastro_acid_fails_against_abilities_that_cannot_be_suppressed` | `data/moves.ts:6442-6445`, `data/abilities.ts:970-1016,2773-2779,4534-4546,5638-5657` |
| `fainted_foe_retargets_and_acupressure_has_generation_specific_fallback` | `sim/battle.ts:2497-2554`, `data/moves.ts:137,18347` |
| `struggle_samples_both_live_foes_and_recoils_once` | `data/moves.ts:13087,18218`, `sim/battle.ts:2523-2554` |
| `counter_uses_last_physical_foe_that_hit_the_actor` | `data/moves.ts:2990`, `sim/pokemon.ts:938-962` |
| `metal_burst_ignores_a_more_recent_allied_hit` | `data/moves.ts:11665`, `sim/pokemon.ts:938-962` |
| `retaliation_distinguishes_moves_when_the_source_faints_before_replying` | `sim/battle-actions.ts:478-482`, `sim/pokemon.ts:842-850`, `data/moves.ts:2684,3018-3022,11665,11993` |
| `sleep_talk_only_executes_replies_that_do_not_require_a_before_turn_callback` | `data/moves.ts:2684,3003-3008,11665,12006-12011,16870` |
| `ally_substitute_and_weakness_policy_share_the_damage_path` | `sim/battle-actions.ts:960-1079`, `data/items.ts:7622` |
| `sleep_talk_calls_a_spread_move_and_spends_only_the_callers_pp` | `sim/battle-actions.ts:312-348`, `data/moves.ts:16870` |
| `field_side_and_group_moves_apply_to_their_own_scope` | `sim/pokemon.ts:812-874`, `data/moves.ts:8162,9015,10293,17510` |
| `both_hits_on_an_ally_can_trigger_contact_reactions` | `data/moves.ts:3936`, `sim/battle-actions.ts:950-1045,1179-1193` |
| `ally_hits_use_actual_hp_for_drain_and_recoil` | `sim/battle-actions.ts:1044-1045,1443`, `sim/battle.ts:2198-2206` |
| `an_ally_targeted_charge_pays_once_and_checks_protect_on_release` | `sim/battle-actions.ts:339-351`, `data/moves.ts:17228,13966` |
| `charge_moves_resolve_immediately_in_their_matching_weather` | `data/moves.ts:4636,17228,17260`, `data/mods/champions/abilities.ts:69` |
| `move_order_reads_the_new_occupant_and_upper_hand_requires_a_priority_attack` | `data/moves.ts:5498,20194`, `sim/battle.ts:2497-2522` |
| `ally_team_moves_cure_active_slots_and_reserves_with_one_pp_cost` | `data/moves.ts:556,8246`, `sim/pokemon.ts:812-874` |
| `metal_burst_returns_at_least_one_when_an_hp_hit_is_reduced_to_zero` | `data/moves.ts:11665-11679`, `sim/pokemon.ts:938-962` |
| `rampaging_moves_sample_a_new_foe_during_a_lock` | `data/moves.ts:13087,13296,19380`, `sim/battle.ts:2497-2554` |
| `mirror_coat_uses_the_last_special_hit_even_after_a_physical_hit` | `data/moves.ts:2990,11993`, `sim/pokemon.ts:938-962` |
| `comeuppance_uses_the_last_received_damage_even_from_the_second_foe` | `data/moves.ts:2684,11665`, `sim/pokemon.ts:938-962` |
| `truant_checks_the_user_once_even_when_a_spread_move_hits_three_targets` | `data/abilities.ts:5193`, `sim/battle-actions.ts:312-348` |
| `acupressure_boosts_the_selected_living_ally` | `data/moves.ts:137-159`, `sim/battle.ts:2497-2522` |
| `acupressure_on_its_substituted_user_only_fails_in_gen4` | `data/moves.ts:137-167`, `data/mods/gen4/moves.ts:2-25` |
| `rest_sleepers_only_count_down_until_they_wake` | `data/conditions.ts:66-81,179`, `data/mods/gen4/conditions.ts:38-53`, `data/moves.ts:14988-14993` |
| `rest_sleeper_acts_on_the_waking_turn_and_with_snore` | `data/conditions.ts:66-81`, `data/moves.ts:17165` |
| `explosion_and_self_destruct_halve_the_defense_only_once` | `sim/battle-actions.ts:1769-1771` |

## tests/test_doubles_moves.rs

| Function | Sources |
| --- | --- |
| `helping_hand_boosts_ally_damage_passes_substitute_and_fails_without_pending_ally` | `data/moves.ts:8579-8612`, `sim/battle-actions.ts:688`, `data/moves.ts:8593` |
| `coaching_aromatic_mist_and_decorate_target_rules_and_slot_orders` | `data/moves.ts:591,2593,3394` |
| `pollen_puff_heals_ally_damages_foe_and_respects_protect_bulletproof_and_heal_block` | `data/moves.ts:13567-13599`, `data/mods/gen7/moves.ts:691` |
| `floral_healing_and_heal_pulse_exact_amounts_terrain_mega_launcher_and_heal_block` | `data/moves.ts:5824,8405`, `data/mods/gen5/moves.ts:360`, `data/mods/gen7/moves.ts:214,341` |
| `life_dew_jungle_healing_and_howl_group_scopes_and_generations` | `data/moves.ts:9015,9863,10293`, `data/mods/gen7/moves.ts:444`, `data/mods/champions/moves.ts:491` |
| `gear_up_and_magnetic_flux_boost_only_plus_minus_actives_not_bench` | `data/moves.ts:6484,10833` |
| `aromatherapy_and_heal_bell_team_cure_toxic_reset_and_gen_immunities` | `data/moves.ts:556,8246`, `data/mods/gen4/moves.ts:26,622`, `data/mods/gen5/moves.ts:18,349`, `data/mods/gen7/moves.ts:303` |
| `beat_up_hits_per_healthy_teammate_including_ally_and_triggers_justified` | `data/moves.ts:1150`, `data/mods/gen4/moves.ts:72` |
| `beat_up_hit_power_from_base_attack_and_focus_sash_and_sturdy_per_hit` | `data/moves.ts:1150-1168`, `data/items.ts:2281-2297`, `data/abilities.ts:4684-4700`, `data/mods/gen4/items.ts:147-166` |
| `focus_sash_protects_shedinja_in_the_second_foe_or_ally_slot_once` | `data/moves.ts:9966-9995`, `data/items.ts:2281-2297`, `data/mods/gen4/items.ts:147-166` |
| `fling_berry_ignores_unnerve_and_ability_changes_start_costar_hospitality_and_end_gas` | `data/moves.ts:5739`, `data/moves.ts:15328,4865`, `data/abilities.ts:698,1875,2934-2967` |
| `skill_swap_role_play_entrainment_and_doodle_flags_and_on_start` | `data/moves.ts:3819,4865,15328,16594`, `sim/battle.ts:1335-1369` |
| `tailwind_duration_by_gen_wind_rider_wind_power_and_same_turn_speed` | `data/moves.ts:18882`, `data/mods/gen4/moves.ts:1382`, `data/abilities.ts:5522-5565` |
| `trick_room_toggles_activates_for_five_turns_and_inverts_order` | `data/moves.ts:19947` |
| `court_change_swaps_all_modeled_side_conditions_and_leaves_guards` | `data/moves.ts:3035-3101`, `data/moves.ts:3045`, `data/moves.ts:20832` |
| `perish_song_hits_all_actives_respects_soundproof_and_does_not_reset` | `data/moves.ts:13238` |
| `haze_resets_all_actives_and_clear_smog_resets_only_hit_recipient` | `data/moves.ts:8162,2557` |
| `foe_side_hazards_pressure_and_magic_bounce_from_slot_1` | `data/moves.ts:17507,17821,17965,19756`, `data/abilities.ts:2438,3438` |
| `fake_out_per_slot_first_turn_and_switch_reset` | `data/moves.ts:5093` |
| `aroma_veil_blocks_mental_volatiles_and_psychic_noise_unless_mold_breaker` | `data/abilities.ts:234-248`, `data/moves.ts:3693,4760,8279,14084,18981,19708` |
| `spread_stat_drop_moves_apply_per_recipient_with_immunities` | `data/moves.ts:1792,4666,9475,17089,18240` |
| `expanding_force_and_rising_voltage_terrain_and_grounded_rules` | `data/moves.ts:4949,15142` |
| `steel_roller_and_ice_spinner_terrain_clearing_and_failure_without_terrain` | `data/moves.ts:9422,17900` |
| `make_it_rain_drops_spa_once_across_two_targets` | `data/moves.ts:10941`, `data/mods/champions/moves.ts:599` |
| `round_and_echoed_voice_sound_mechanics_in_doubles` | `data/moves.ts:4409,15502` |
| `fling_bestow_and_trick_on_ally_and_foe` | `data/moves.ts:1237,5739,19872` |
| `fling_starts_unburden_after_the_hit` | `data/moves.ts:5739-5789`, `data/abilities.ts:5247-5264` |
| `fling_uses_the_items_available_in_each_generation` | `data/moves.ts:5739-5789`, `sim/dex-items.ts:146-150`, `data/items.ts:5061-5072,5834-5845,7867-7878` |
| `klutz_blocks_fling_from_gen5_and_embargo_in_every_generation` | `sim/pokemon.ts:900-907`, `data/mods/gen4/moves.ts:491-519` |
| `flung_mental_herb_cures_the_target` | `data/items.ts:3909-3946` |
| `fling_uses_the_held_item_damage_modifier_before_removal` | `data/moves.ts:5739-5789`, `data/mods/gen4/items.ts:242-264` |
| `fling_keeps_the_item_only_when_it_has_no_target` | `data/moves.ts:5739-5789`, `sim/battle-actions.ts:578-582` |
| `flung_shell_bell_does_not_heal_the_user` | `sim/battle-actions.ts:606,1030`, `data/items.ts:5683-5687` |
| `flung_life_orb_does_not_recoil_against_a_substitute` | `data/mods/gen4/items.ts:242-264`, `data/items.ts:3433-3437` |
| `fling_consumes_the_item_when_accuracy_misses` | `data/moves.ts:5776-5788` |
| `fling_consumes_the_item_when_destiny_bond_faints_the_user` | `sim/battle-actions.ts:1030-1039` |
| `fling_keeps_the_item_when_gulp_missile_faints_the_user` | `data/moves.ts:5779-5787`, `sim/pokemon.ts:1890-1891` |
| `fling_at_a_commanding_ally_keeps_the_item_only_in_champions` | `data/mods/champions/scripts.ts:199-201`, `sim/battle-actions.ts:688-696` |
| `champions_make_it_rain_and_rock_slide_exact_bp_accuracy_and_secondaries` | `data/mods/champions/moves.ts:599,836` |
| `champions_milk_drink_ally_dragon_cheer_sound_and_order_up_live_tatsugiri` | `data/mods/champions/moves.ts:252,642,708` |
| `stench_and_toxic_chain_ignore_status_moves`, `stench_ignores_status_moves_aimed_at_the_ally` | `data/abilities.ts:4613-4627,5102-5110` |
| `stench_and_toxic_chain_ignore_failed_first_turn_moves` | `data/abilities.ts:4613-4627,5102-5110`, `data/moves.ts:5102-5107,5488-5493` |
| `status_and_absorbed_moves_do_not_activate_damage_reactions_in_doubles`, `damaging_spread_hits_still_activate_damage_reactions` | `data/abilities.ts:2250-2255,4477-4481,5352-5360,5430-5435`, `data/items.ts:58-74,756-772` |
| `champions_move_data_overrides_bp_accuracy_flags_and_secondaries` | `data/mods/champions/moves.ts:121,145,149,205,240,260,390,402,451,620,625,629,885,929,991,1035` |
| `beat_up_species_stats_do_not_depend_on_iv_nature_or_investment` | `data/moves.ts:1150-1168`, `data/pokedex.ts:14108-14121` |
| `take_down_recoil_is_a_quarter_of_the_damage_in_doubles` | `data/moves.ts:18922-18935`, `sim/battle-actions.ts:1443-1444`, `data/mods/gen4/scripts.ts:184` |
| `blizzard_and_air_cutter_are_wind_moves_in_doubles` | `data/moves.ts:236-249,1491-1510`, `data/abilities.ts:5522-5565` |
| `destiny_bond_only_faints_an_opposing_attacker` | `data/moves.ts:3503-3504`, `sim/pokemon.ts:758` |
| `destiny_bond_faints_the_attacker_after_a_spread_move_damages_every_foe` | `data/moves.ts:3503-3513`, `sim/battle-actions.ts:1010,1039`, `sim/battle.ts:2677-2681` |
| `destiny_bond_faints_the_attacker_whichever_beat_up_hit_knocks_out` | `data/moves.ts:1150-1168,3503-3513`, `sim/battle-actions.ts:956,1039`, `data/items.ts:3433-3437` |
| `destiny_bond_stops_the_attackers_knockout_boost_and_item_theft` | `data/abilities.ts:2478-2496,2750-2755`, `sim/pokemon.ts:1890-1891`, `sim/battle.ts:2671-2673` |
| `sheer_force_leaves_status_moves_unchanged_in_doubles` | `data/abilities.ts:4203-4217` |
| `sheer_force_attacks_with_secondaries_pay_no_life_orb_recoil_in_doubles` | `data/abilities.ts:4203-4217`, `sim/battle-actions.ts:604-611`, `data/moves.ts:3632-3650,19396-19444` |
| `glaive_rush_exposes_only_its_slot_to_both_foes_and_the_ally`, `glaive_rush_exposure_lasts_until_its_slot_acts`, `glaive_rush_exposure_needs_a_hit_and_ends_on_a_lost_action_but_not_on_a_pass` | `data/moves.ts:6653-6684`, `sim/battle-actions.ts:312,802` |
| `spread_move_applies_its_effect_to_a_disguised_mimikyu`, `blocked_hit_pops_the_balloon_removes_items_and_pivots_in_doubles`, `fixed_damage_and_counter_are_blocked_by_disguise_in_doubles`, `immune_moves_leave_disguise_intact_in_doubles`, `ally_damage_is_blocked_by_disguise`, `substitute_takes_the_hit_for_disguise_and_ice_face_in_doubles`, `later_hits_damage_the_broken_forme_in_doubles`, `beat_up_only_loses_its_first_hit_on_the_disguise` | `data/abilities.ts:970-1016,1970-2026`, `data/items.ts:185-210`, `sim/battle-actions.ts:720-727,1030,1084-1196` |
| `final_gambit_lets_the_target_side_win_a_double_knockout`, `final_gambit_keeps_other_results_and_needs_to_connect` | `data/moves.ts:5307-5326`, `sim/battle.ts:2600-2683` |
| `bypass_substitute_status_moves_act_on_a_substituted_foe` | `data/moves.ts:706,3450,3651,4730,6098,11960,13000,13408,13664,18349,18981,19708` |
| `whirlwind_drags_a_substituted_foe_out` | `data/moves.ts:20767-20781` |
| `status_moves_without_the_bypass_flag_stop_at_a_substitute` | `data/moves.ts:18349,19598,19872,21144` |
| `sound_status_moves_pass_a_substitute_from_gen6` | `data/moves.ts:15851-15867`, `data/mods/gen5/moves.ts:855` |
| `ghost_curse_passes_a_substitute_from_gen5` | `data/moves.ts:3269-3311`, `data/mods/gen4/moves.ts:268` |
| `ally_moves_reach_a_substituted_ally` | `data/moves.ts:591,1237,2593,4062,9863,10293,15328,16594`, `data/mods/gen5/moves.ts:68` |
| `magic_bounce_foe_side_checks_first_foe_semi_invulnerability`, `magic_bounce_foe_side_ignores_fainted_first_foe_semi_invulnerability` | `data/abilities.ts:2450-2459`, `data/mods/gen5/abilities.ts:36-48`, `sim/battle-actions.ts:884-909`, `sim/pokemon.ts:817-829,1553`, `sim/battle.ts:2629` |
| `adjacent_ally_moves_spend_pp_and_fail_against_fainted_partner` | `sim/side.ts:661-670`, `sim/battle.ts:2432-2465,2504-2509` |
| `late_flinch_blocks_instruct_and_dancer_and_survives_pause`, `ally_hit_late_flinch_blocks_foe_instruct` | `data/conditions.ts:198-206`, `data/abilities.ts:2154-2157`, `data/moves.ts:9646-9672`, `data/mods/champions/moves.ts:524-530`, `sim/battle-actions.ts:376-402` |

## tests/test_doubles_options.rs

| Function | Sources |
| --- | --- |
| `pollen_puff_under_heal_block_omits_ally_target_and_keeps_foes` | `sim/pokemon.ts:1025-1030`, `sim/side.ts:661-670` |
| `adjacent_ally_moves_offered_and_parsed_with_fainted_partner` | `sim/side.ts:661-670`, `sim/battle.ts:2432-2465` |

## tests/test_doubles_perf.rs

| Function | Sources |
| --- | --- |
| `random_foe_targets_redirect_to_one_hit` | `sim/battle.ts:2497-2547`, `data/moves.ts:6045-6070` |
| `quick_draw_and_quick_claw_share_the_advanced_outcome` | `data/abilities.ts:3736-3745`, `data/items.ts:5015-5028` |

## tests/test_doubles_preview_ally.rs

| Function | Sources |
| --- | --- |
| `test_vgc_preview_entry_abilities_run_by_speed` | `data/abilities.ts:2194-2207`, `data/mods/gen4/abilities.ts:103-110,234-236` |
| `vgc_preview_unselected_do_not_boost_last_respects_or_supreme_overlord` | `data/moves.ts:10103`, `data/abilities.ts:4743-4766`, `sim/battle.ts:2618,2821-2828`, `sim/side.ts:1042` |
| `test_tackle_damages_only_the_ally` | `sim/battle-actions.ts:334-348` |
| `test_ground_move_has_no_effect_on_flying_ally` | `sim/battle-actions.ts:339,720-730` |
| `test_thunder_wave_fails_on_ground_ally` | `data/moves.ts:19598-19611`, `sim/battle-actions.ts:339,720-730` |

## tests/test_doubles_security.rs

| Function | Sources |
| --- | --- |
| `test_pain_split_caps_at_maxhp_and_continues_generating_branches` | `data/moves.ts:13142-13149` |

## tests/test_doubles_showdown_f2.rs

| Function | Sources |
| --- | --- |
| `test_uturn_faint_from_rough_skin_in_singles_does_not_force_switch` | `data/abilities.ts:3939-3945`, `data/mods/gen4/abilities.ts:383-390`, `sim/pokemon.ts:1603-1608` |
| `test_uturn_faint_from_rocky_helmet_or_gen4_rough_skin_does_not_force_switch` | `data/items.ts:5321-5335`, `data/mods/gen4/abilities.ts:383-390`, `sim/battle-actions.ts:1370` |

## tests/test_doubles_struggle.rs

| Function | Sources |
| --- | --- |
| `deals_typeless_damage_to_either_foe_and_recoils_from_max_hp` | `data/moves.ts:18218-18238`, `sim/battle.ts:2497,2554`, `sim/battle-actions.ts:1441`, `data/mods/gen4/scripts.ts:181` |
| `protect_and_full_paralysis_prevent_recoil` | `data/moves.ts:13966-13999,18218-18238`, `sim/battle-actions.ts:1044`, `data/conditions.ts:41`, `data/mods/champions/conditions.ts:5` |
| `resumes_struggle_after_a_pivot` | `sim/battle.ts:2954` |

## tests/test_doubles_turn.rs

| Function | Sources |
| --- | --- |
| `test_end_of_turn_runs_once_per_slot` | `data/moves.ts:13978`, `sim/battle-queue.ts:315-322` |
| `test_choice_without_move_ignores_ally_target` | `sim/battle.ts:2830`, `sim/battle-actions.ts:334-348` |
| `test_slush_rush_acts_first_in_snow_unless_weather_is_suppressed` | `data/abilities.ts:4349-4353`, `sim/field.ts:101-124` |
| `test_blizzard_cannot_miss_either_foe_in_snow` | `data/moves.ts:1500-1502` |
| `test_ice_body_heals_the_second_slot_in_snow` | `data/abilities.ts:1957-1961` |
| `test_replacement_of_a_fainted_protector_starts_without_a_protect_streak`, `test_double_replacement_clears_the_protect_streak_of_both_slots` | `data/conditions.ts:443-466`, `sim/battle.ts:2629`, `sim/pokemon.ts:1556` |
| `test_focus_punch_and_avalanche_ignore_damage_from_the_previous_turn` | `data/moves.ts:912-915,6018-6036`, `sim/battle.ts:1737-1744` |
| `test_pivot_pause_keeps_the_damage_but_avalanche_ignores_the_replacement`, `test_a_copied_dance_keeps_the_damage_the_dancer_dealt` | `data/moves.ts:912-915,6018-6036` |
| `test_ejected_pokemon_drops_its_pending_action_when_replaced`, `test_pivot_after_an_ejection_resumes_only_the_partner` | `sim/battle.ts:3081-3095`, `sim/battle-actions.ts:123-124`, `sim/battle-queue.ts:334-343` |

## tests/test_gen1.rs

| Function | Sources |
| --- | --- |
| `test_night_shade_deals_user_level_to_a_normal_type` | `data/mods/gen1/moves.ts:561-565`, `data/mods/gen1/scripts.ts:780-782` |
| `test_super_fang_halves_the_current_hp_of_a_ghost_type` | `data/mods/gen1/moves.ts:898-902`, `data/moves.ts:18472-18474` |
| `test_seismic_toss_breaks_a_weak_substitute_without_hurting_its_owner` | `data/mods/gen1/moves.ts:716-720,835-895` |
| `test_fixed_damage_misses_a_digging_target` | `data/mods/gen1/conditions.ts:318-327` |
| `test_counter_returns_twice_the_seismic_toss_damage` | `data/mods/gen1/moves.ts:146-230`, `sim/battle.ts:2164-2169` |
| `test_cannot_use_move_after_waking_when_only_a_chance_to_wake_up` | `data/mods/gen1/conditions.ts:62-82` |
| `test_sleep_can_end_on_the_first_turn` | `data/mods/gen1/conditions.ts:62-82` |
| `test_sleep_lasts_one_to_seven_turns_with_equal_chance` | `data/mods/gen1/conditions.ts:62-82` |
| `test_foe_acts_once_when_a_sleeping_pokemon_selects_a_missable_move` | `data/mods/gen1/conditions.ts:70-78` |
| `test_confused_sleeping_pokemon_does_not_hit_itself` | `data/mods/gen1/conditions.ts:70-78,144-145` |
| `test_rest_loses_two_turns` | `data/mods/gen1/moves.ts:690-692`, `data/mods/gen1/conditions.ts:71-82` |
| `test_thunderwave_into_substitute`, `test_sleep_powder_into_substitute`, `test_leech_seed_into_substitute_drains_the_pokemon_behind_it`, `test_substitute_blocks_poison_and_stat_drop_moves` | `data/mods/gen1/moves.ts:835-847` |
| `test_substitute_blocks_secondary_burn_freeze_and_paralysis` | `data/mods/gen1/moves.ts:848-895`, `data/mods/gen1/scripts.ts:574-576,719` |
| `test_recharge_turn_runs_the_end_of_turn_when_the_foe_switches` | `data/mods/gen1/scripts.ts:163-166,193-196`, `data/mods/gen1/conditions.ts:108-121` |
| `test_replacing_fainted_pokemon_does_not_run_the_end_of_turn`, `test_replacing_both_fainted_pokemon_takes_no_residual` | `sim/battle.ts:2652-2655`, `sim/battle-actions.ts:198-200` |
| `test_fainting_from_residuals_cancels_the_slower_action`, `test_residuals_after_hurting_itself_cancel_the_slower_action`, `test_explosion_ends_the_turn_without_residuals`, `test_explosion_cancels_the_slower_status_move`, `test_fainting_on_entry_cancels_the_slower_switch` | `data/mods/gen1/scripts.ts:163-166,285-294`, `sim/battle.ts:2652-2655`, `sim/battle-actions.ts:198-200` |
| `test_knocking_out_the_foe_avoids_the_residuals`, `test_residuals_follow_each_action_and_keep_their_total`, `test_toxic_and_leech_seed_follow_the_action_in_that_order`, `test_status_from_the_slower_side_waits_until_the_next_action`, `test_two_turn_move_takes_the_residual_on_both_turns` | `data/mods/gen1/scripts.ts:285-294`, `data/mods/gen1/conditions.ts:12-29,108-129`, `data/mods/gen1/moves.ts:436-464` |
| `test_residuals_reach_a_pokemon_that_cannot_act` | `data/mods/gen1/scripts.ts:163-166,193-196` |
| `test_switching_in_takes_the_status_damage_before_the_foe_acts` | `data/mods/gen1/conditions.ts:26-28,122-124`, `sim/battle-actions.ts:198-200` |
| `test_recharge_waits_when_the_foe_faints_before_it` | `sim/battle.ts:2652-2655`, `data/mods/gen1/conditions.ts:275-287` |
| `test_flinch_cancels_the_recharge_even_if_the_foe_faints_afterwards` | `data/mods/gen1/conditions.ts:169-171` |
| `test_confusion_damage_behind_a_substitute_goes_to_the_foes_substitute` | `sim/battle.ts:2254-2280` |
| `test_explosion_breaking_a_substitute_leaves_the_user_standing`, `test_explosion_faints_the_user_unless_it_breaks_a_substitute`, `test_missed_explosion_faints_the_user` | `data/mods/gen1/scripts.ts:398-410,509-515` |
| `test_hyper_beam_breaking_a_substitute_does_not_recharge`, `test_multi_hit_move_stops_once_the_substitute_breaks` | `data/mods/gen1/scripts.ts:492-495,711-716`, `data/mods/gen1/moves.ts:803-897` |
| `test_recoil_is_skipped_when_the_substitute_breaks`, `test_drain_is_skipped_when_the_substitute_breaks`, `test_confusion_secondary_passes_only_a_surviving_substitute` | `data/mods/gen1/moves.ts:864-884` |
| `test_counter_damages_the_substitute_of_the_foe`, `test_counter_uses_the_damage_of_an_earlier_turn_until_another_move_is_used`, `test_counter_fails_against_a_foe_that_has_not_moved_since_the_state_was_built` | `data/mods/gen1/moves.ts:146-228`, `data/mods/gen1/scripts.ts:7-11,352`, `sim/side.ts:288-289` |
| `test_counter_doubles_the_confusion_damage_after_a_counterable_move` | `data/mods/gen1/moves.ts:146-228`, `sim/battle.ts:2254-2258` |

## tests/test_gen2.rs

| Function | Sources |
| --- | --- |
| `test_crit_keeps_stat_stages_only_when_attack_stage_is_higher` | `data/mods/gen2/scripts.ts:586-600` |
| `test_crit_ignores_burn_and_screens_only_when_it_ignores_stat_stages` | `data/mods/gen2/scripts.ts:35-40,46-54,586-600` |
| `test_mean_look_and_spider_web_remove_the_switches_of_the_target` | `data/moves.ts:11511-11513,17483-17485`, `data/conditions.ts:208-217` |
| `test_switching_out_the_trapper_frees_the_target` | `sim/battle-actions.ts:130-134`, `sim/pokemon.ts:1548-1552,2070-2080` |
| `test_replacing_a_fainted_trapper_frees_the_target` | `sim/battle.ts:2629`, `sim/pokemon.ts:1548-1552` |
| `test_roaring_out_the_trapper_frees_the_target` | `sim/battle-actions.ts:130-134`, `sim/pokemon.ts:1548-1552` |
| `test_baton_pass_by_the_trapper_keeps_the_target_trapped` | `sim/pokemon.ts:1267-1288`, `data/mods/gen4/conditions.ts:102-105` |
| `test_trapped_pokemon_can_still_baton_pass_out` | `data/conditions.ts:208-217` |
| `test_recharge_turn_runs_the_end_of_turn_when_the_foe_switches` | `data/mods/gen2/scripts.ts:114-119`, `data/mods/gen2/conditions.ts:80-92` |
| `test_slow_baton_pass_runs_the_end_of_turn_after_the_relay` | `data/mods/gen2/scripts.ts:139`, `data/mods/gen2/conditions.ts:80-92`, `sim/battle.ts:3019-3022,3081-3095` |
| `test_replacing_fainted_pokemon_does_not_run_the_end_of_turn` | `sim/battle.ts:3019-3022`, `sim/battle-actions.ts:198-200` |
| `test_fainting_from_residuals_cancels_the_slower_action`, `test_residuals_after_hurting_itself_cancel_the_slower_action`, `test_explosion_cancels_the_slower_action_and_its_residuals`, `test_explosion_cancels_the_slower_status_move` | `data/mods/gen2/scripts.ts:114-119,139`, `sim/battle.ts:2656-2662` |
| `test_knocking_out_the_foe_avoids_the_residuals`, `test_residuals_follow_each_action_and_keep_their_total`, `test_status_from_the_slower_side_waits_until_the_next_action`, `test_two_turn_move_takes_the_residual_on_the_charging_turn` | `data/mods/gen2/scripts.ts:139`, `data/mods/gen2/conditions.ts:2-15,80-115`, `data/mods/gen2/moves.ts:297-317` |
| `test_residuals_reach_a_pokemon_that_cannot_act`, `test_recharging_against_a_fast_baton_pass_takes_the_residual_once` | `data/mods/gen2/scripts.ts:114-119` |
| `test_sleep_talk_takes_the_residual_once`, `test_sleep_talk_calling_baton_pass_takes_the_residual` | `data/mods/gen2/scripts.ts:137-139`, `data/mods/gen2/moves.ts:647-664` |
| `test_pursuit_against_baton_pass_takes_the_residual_once` | `data/mods/gen2/scripts.ts:139` |
| `test_fainting_after_sleep_talk_calls_baton_pass_asks_for_a_replacement` | `data/mods/gen2/scripts.ts:137-139`, `data/mods/gen2/moves.ts:297-317,647-664`, `sim/battle.ts:2656-2662`, `sim/battle-actions.ts:89-96,130-132` |
| `test_switching_in_takes_the_status_damage_before_the_foe_acts`, `test_dragged_pokemon_takes_no_status_damage_on_entry`, `test_pursuit_knockout_leaves_no_status_damage` | `data/mods/gen2/conditions.ts:12-14,90-92,112-114`, `sim/battle-actions.ts:198-200` |
| `test_fast_baton_pass_charges_the_recipient_and_the_pending_foe`, `test_baton_pass_without_reserves_avoids_the_residuals` | `data/mods/gen2/scripts.ts:139`, `sim/battle-actions.ts:198-200` |
| `test_partial_trap_damage_comes_before_leftovers_and_perish_song`, `test_perish_song_comes_before_leftovers` | `data/mods/gen2/conditions.ts:157-164`, `data/mods/gen2/moves.ts:474-480`, `data/mods/gen2/items.ts:104-108` |
| `test_future_sight_hits_before_sand_damage` | `data/mods/gen2/conditions.ts:197-214` |
| `test_leftovers_start_with_the_faster_side_after_a_priority_move` | `sim/battle.ts:408-427,2869-2875` |
| `test_recharge_waits_while_the_knocked_out_target_is_replaced`, `test_recharge_waits_for_the_recipient_of_a_slower_baton_pass` | `data/conditions.ts:364-378`, `sim/battle.ts:2656-2662,3019-3028` |
| `test_knockout_on_switch_in_keeps_the_pending_switch` | `sim/battle.ts:2656-2662` |
| `test_roar_and_whirlwind_only_work_as_the_last_action`, `test_sleep_talk_roar_only_works_as_the_last_action` | `data/mods/gen2/moves.ts:600-609,817-826` |
| `test_counter_and_mirror_coat_damage_the_substitute_of_the_foe`, `test_counter_and_mirror_coat_fail_when_the_own_substitute_took_the_hit` | `data/mods/gen2/moves.ts:86-104,371-389`, `data/mods/gen2/scripts.ts:291,321-330` |
| `test_counter_fails_after_the_foe_hurts_itself_in_confusion` | `data/mods/gen2/moves.ts:86-104`, `data/mods/gen2/conditions.ts:130-155` |
| `test_drain_moves_fail_against_a_substitute`, `test_recoil_from_hitting_a_substitute_is_one_hp`, `test_trapping_moves_do_not_trap_through_a_substitute`, `test_swagger_raises_attack_behind_a_substitute_without_confusing` | `data/mods/gen2/moves.ts:684-749` |
| `test_confusion_damage_uses_the_modified_stats` | `data/mods/gen2/conditions.ts:130-155`, `data/mods/gen2/scripts.ts:10-67` |

## tests/test_move_data.rs

| Function | Sources |
| --- | --- |
| `swagger_accuracy_follows_the_generation` | `data/moves.ts:18562-18579`, `data/mods/gen6/moves.ts:144-147` |
| `take_down_recoil_is_a_quarter_of_the_damage` | `data/moves.ts:18922-18935` |
| `bypass_substitute_moves_match_showdown` | `flags.bypasssub` of each move in `data/moves.ts`, `data/mods/gen4/moves.ts`, `data/mods/gen5/moves.ts` and `data/mods/champions/moves.ts` |
| `faster_quick_attack_moves_before_slower_extreme_speed` | `data/mods/gen4/moves.ts:442-445` |
| `move_table_matches_showdown` | The moves that `scripts/generate-move-data.mjs` reads from `Dex.mod` of gen1 to gen3 |

## tests/test_state_validation.rs

| Function | Sources |
| --- | --- |
| `a_taunt_duration_gen3_cannot_reach_is_an_error` | `data/mods/gen3/moves.ts:627` |
| `a_pending_move_the_active_lacks_is_an_error`, `a_pending_move_the_active_lacks_still_leaves_an_option` | `sim/side.ts:624` |

## tests/test_state_text.rs

| Function | Sources |
| --- | --- |
| `rockruff_dusk_is_read_and_written_back` | `data/pokedex.ts:14108-14121` |
| `every_gen9_species_is_in_the_enum` | `tests/fixtures/gen9_species.txt` lists the gen9 species of `data/pokedex.ts` that `data/formats-data.ts` does not mark as `isNonstandard` |

## tests/test_speed_tie.rs

| Function | Sources |
| --- | --- |
| File level | `sim/battle.ts:443-472`, `data/moves.ts:1351-1367,9727-9743,13977-13979,20275-20288`, `data/mods/gen1/moves.ts:82-90` |

## tests/test_pending_branches.rs

| Function | Sources |
| --- | --- |
| `full_paralysis_keeps_its_chance_after_a_paralyzed_foe_without_effect` | `data/conditions.ts:40-45`, `data/mods/gen1/conditions.ts:37-50`, `data/mods/gen2/conditions.ts:20-25`, `data/mods/gen4/conditions.ts:15-20`, `data/mods/champions/conditions.ts:4-9` |
| `full_paralysis_keeps_its_chance_after_a_sleeping_foe` | `data/mods/gen1/conditions.ts:37-50,71-78`, `data/mods/gen2/conditions.ts:20-25`, `data/mods/gen4/conditions.ts:15-20` |
| `full_paralysis_keeps_its_chance_after_a_frozen_foe` | `data/mods/gen1/conditions.ts:37-50,94-98` |
| `seismic_toss_equal_to_the_confusion_damage_hits_once_per_turn` | `data/mods/gen1/conditions.ts:37-50,145-164`, `data/mods/gen1/moves.ts:716-720` |
| `trick_room_from_both_sides_stays_active_when_the_first_is_fully_paralyzed` | `data/moves.ts:19956-19975`, `data/conditions.ts:40-45`, `data/mods/gen4/conditions.ts:15-20`, `data/mods/champions/conditions.ts:4-9` |
| `charge_beam_keeps_its_boost_chance_when_the_foe_triggers_the_ability_of_its_user` | `data/moves.ts:2321-2341`, `data/abilities.ts:2344-2352,4647-4655` |

## tests/test_prankster_dark.rs

| Function | Sources |
| --- | --- |
| File level | `sim/battle-actions.ts:474-477,554,571-588,731-754`, `sim/battle.ts:2690,2995`, `data/abilities.ts:1632,2438-2460,3426-3432,5546-5554`, `data/moves.ts:3269,5882,13278,17237,19070`, `data/mods/champions/moves.ts:156` |

## tests/test_hp_range.rs

| Function | Sources |
| --- | --- |
| File level | `data/moves.ts:3503-3513,13142-13149`, `data/abilities.ts:2404-2411,4404-4409`, `sim/battle.ts:2197-2208,2306`, `sim/pokemon.ts:1677-1689` |
| `black_sludge_takes_an_eighth_of_the_maximum_hp_until_the_holder_faints`, `black_sludge_heals_a_poison_type_by_a_sixteenth_of_the_maximum_hp` | `data/items.ts:552-558` |
| `black_sludge_does_not_damage_a_holder_with_magic_guard` | `data/abilities.ts:2467-2472` |
| `poison_heal_does_not_revive_a_holder_fainted_by_black_sludge` | `data/mods/gen4/items.ts:19-23`, `data/items.ts:550-558`, `data/abilities.ts:3334-3339`, `sim/battle.ts:2139-2142` |
| `draining_move_keeps_a_user_alive_after_contact_damage` | `sim/battle.ts:2197-2208`, `sim/battle-actions.ts:1180-1183`, `data/abilities.ts:3940-3945` |
| `draining_move_keeps_a_user_alive_after_innards_out` | `sim/battle.ts:2197-2208`, `sim/battle-actions.ts:1180-1183`, `data/abilities.ts:2142-2148` |
| `weather_ability_heals_before_black_sludge` | `data/conditions.ts:509,688`, `data/abilities.ts:1113-1120,1957-1961,3761-3766`, `data/items.ts:550-558`, `data/mods/gen4/conditions.ts:146-158` |
| `sitrus_berry_is_eaten_before_a_weather_ability_heals` | `data/items.ts:5778-5788`, `data/abilities.ts:1113-1117,1957-1961,3761-3766` |
| `shell_bell_holder_still_heals_with_a_draining_move_after_contact_damage` | `data/items.ts:5682-5687`, `sim/battle.ts:2197-2208` |
| `solar_power_acts_before_leftovers` | `data/conditions.ts:587`, `data/abilities.ts:4404-4409`, `data/items.ts:3358-3362` |
| `shell_bell_does_not_revive_the_user_of_explosion` | `sim/battle-actions.ts:568-571,583-585`, `sim/battle.ts:2306`, `data/items.ts:5683-5687` |

## tests/test_sleep_talk.rs

| Function | Sources |
| --- | --- |
| File level | `data/moves.ts:16870-16906`, `data/mods/gen2/moves.ts:647-664`, `data/mods/gen3/moves.ts:557-579`, `data/conditions.ts:47-82`, `data/mods/gen2/conditions.ts:27-56`, `data/mods/gen3/conditions.ts:2-42`, `data/mods/gen4/conditions.ts:22-54`, `data/mods/champions/conditions.ts:11-30` |

## tests/test_gen3.rs

| Function | Sources |
| --- | --- |
| `test_gen3_partial_trapping_does_not_reach_a_substituted_target`, `test_gen3_nightmare_fails_against_a_substitute` | `data/mods/gen4/moves.ts:1310`, `sim/battle-actions.ts:1122-1127` |
| `test_spikes_damage_by_layers` | `data/mods/gen4/moves.ts:1270-1274` |
| `test_entry_abilities_need_the_entrant_to_survive_spikes` | `data/mods/gen4/moves.ts:1270-1274`, `sim/battle-actions.ts:195-212` |
| `test_spikes_spare_flying_and_levitate_pokemon` | `data/mods/gen4/moves.ts:1271`, `sim/pokemon.ts:2170-2182` |
| `test_skull_bash_raises_defense_while_charging` | `data/moves.ts:16629-16654` |
| `test_swagger_and_flatter_raise_stats_despite_stat_drop_immunity`, `test_stat_drops_from_the_opponent_are_blocked_by_abilities_and_substitute`, `test_substitute_blocks_swagger_and_flatter` | `data/abilities.ts:523-542,1941-1955,5485-5504`, `data/mods/gen3/moves.ts:639-642`, `data/mods/gen4/moves.ts:1305-1342` |
| `test_howl_raises_the_users_attack_against_soundproof` | `data/mods/gen7/moves.ts:444-451` |
| `test_knockout_on_switch_in_cancels_the_pending_switch` | `sim/battle.ts:2656-2667,2918-2928` |
| `test_fainted_air_lock_no_longer_suppresses_the_weather`, `test_rain_dish_heals_once_air_lock_faints_to_poison` | `sim/field.ts:106-116` |
| `test_gen3_endure_changes_only_lethal_damage_and_sturdy_does_not_save` | `data/mods/gen4/moves.ts:430-441`, `data/mods/gen4/abilities.ts:493-497` |
| `test_recharge_turn_runs_the_end_of_turn_when_the_foe_switches` | `data/conditions.ts:364-373`, `sim/battle.ts:3019-3022` |
| `test_slow_baton_pass_runs_the_end_of_turn_after_the_relay` | `sim/battle.ts:3019-3022,3081-3095` |
| `test_replacing_fainted_pokemon_does_not_run_the_end_of_turn` | `sim/battle.ts:3019-3033` |
| `test_leftovers_heals_before_poison_damage`, `test_leech_seed_drains_before_poison_damage`, `test_rain_dish_and_shed_skin_act_before_poison_damage` | `data/mods/gen3/abilities.ts:189-199`, `data/mods/gen4/abilities.ts:417-421`, `data/mods/gen4/items.ts:233-237`, `data/mods/gen4/moves.ts:737-744`, `data/mods/gen4/conditions.ts:55-59` |
| `test_wish_heals_before_sand_damage` | `data/mods/gen4/moves.ts:1518-1533`, `data/mods/gen4/conditions.ts:152-155` |
| `test_leftovers_heals_before_partial_trap_and_perish_song`, `test_future_sight_hits_after_the_residuals_of_each_pokemon` | `data/mods/gen4/items.ts:233-237`, `data/mods/gen4/conditions.ts:105-114,134-137`, `data/mods/gen4/moves.ts:1019-1025` |
| `test_residuals_start_with_the_faster_side_after_a_priority_move`, `test_residuals_follow_the_speed_reached_during_the_turn`, `test_faster_pokemon_takes_all_its_residuals_before_the_slower_one`, `test_tied_pokemon_take_their_residuals_effect_by_effect` | `sim/battle.ts:408-427,2869-2875` |
| `test_recharge_waits_while_the_knocked_out_target_is_replaced`, `test_recharge_waits_for_the_recipient_of_a_slower_baton_pass` | `data/conditions.ts:364-378`, `sim/battle.ts:2656-2667,3019-3028` |
| `test_truant_alternates_after_a_move_without_damage`, `test_truant_holder_that_switches_in_acts_before_it_loafs`, `test_truant_holder_replacing_after_the_end_of_turn_loafs_first`, `test_truant_still_loafs_after_waiting_for_a_faster_baton_pass` | `data/mods/gen3/abilities.ts:244-265` |
| `test_truant_rest_turn_aborts_a_two_turn_move` | `data/mods/gen3/abilities.ts:244-265`, `data/conditions.ts:320-322` |
| `test_truant_keeps_alternating_while_the_holder_sleeps`, `test_truant_alternates_while_the_holder_keeps_using_sleep_talk`, `test_truant_rest_turn_lets_a_sleeping_holder_wake_up`, `test_truant_rest_turn_still_rolls_to_thaw_a_frozen_holder` | `data/mods/gen3/abilities.ts:244-265`, `data/mods/gen3/conditions.ts:24-41`, `data/mods/gen4/abilities.ts:568-574`, `data/mods/gen4/conditions.ts:87-98` |
| `test_gen3_choice_band_lock_follows_the_item` | `data/conditions.ts:349-363`, `data/mods/gen4/items.ts:33-56`, `data/mods/gen4/conditions.ts:119-125` |
| `test_gen3_speed_boost_skips_the_turn_the_holder_switches_or_is_dragged_in`, `test_gen3_speed_boost_skips_a_replacement_that_enters_before_the_end_of_turn`, `test_gen3_speed_boost_acts_on_a_replacement_that_enters_after_the_end_of_turn` | `data/abilities.ts:4454-4461`, `sim/battle-actions.ts:157`, `sim/battle.ts:2918-2928` |
| `test_gen3_speed_boost_skips_the_turn_the_holder_replaces_a_pursued_pokemon` | `data/abilities.ts:4454-4461`, `sim/battle-actions.ts:109-116,157` |

## tests/test_substitute_effects.rs

| Function | Sources |
| --- | --- |
| `weakness_policy_raises_a_holder_of_a_drop_blocking_ability`, `raising_moves_reach_a_holder_of_clear_body_or_clear_amulet`, `drops_from_the_opponent_stay_blocked`, `a_contrary_holder_of_clear_amulet_is_not_lowered_by_a_raising_move`, `hit_triggered_abilities_raise_a_holder_of_clear_amulet` | `data/abilities.ts:523,678,1559,1941,5485`, `data/items.ts:1076`, `sim/battle.ts:2066-2068` |
| `absorbing_abilities_raise_their_holder_behind_a_substitute`, `absorbing_abilities_raise_a_holder_of_clear_amulet` | `data/abilities.ts:2344,2736,4024,4647,5471,5540`, `sim/battle-actions.ts:624-625` |
| `raising_moves_fail_against_a_substitute`, `status_moves_apply_no_volatile_behind_a_substitute`, `strength_sap_fails_against_a_substitute`, `moves_that_bypass_substitute_still_apply_their_volatile`, `infiltrator_passes_a_substitute_from_gen6` | `data/moves.ts:18349`, `data/mods/gen5/moves.ts:855`, `data/abilities.ts:2132-2135` |
| `an_attack_that_breaks_a_substitute_applies_no_volatile`, `an_attack_stopped_by_a_substitute_applies_no_volatile`, `effects_on_the_user_survive_a_substitute` | `sim/battle-actions.ts:1122-1127,1251-1255` |
| `hit_triggered_items_raise_a_holder_of_clear_body`, `moves_without_damage_trigger_no_hit_reaction_behind_a_substitute`, `an_absorbed_move_consumes_no_item_behind_a_substitute` | `data/abilities.ts:523,2251,3773,4570,4647,5003,5431`, `data/items.ts:64,762` |
| `clear_smog_keeps_the_boosts_of_a_substituted_target`, `clear_smog_resets_the_boosts_it_reaches` | `data/moves.ts:2566`, `sim/battle-actions.ts:1122-1127` |
| `champions_stalwart_attacks_pass_a_substitute`, `a_substitute_takes_the_attacks_without_stalwart`, `champions_stalwart_status_moves_pass_a_substitute`, `a_foe_neutralizing_gas_stops_champions_stalwart` | `data/mods/champions/abilities.ts:110-117` |

## tests/test_untargeted_abilities.rs

| Function | Sources |
| --- | --- |
| `rain_dance_does_not_heal_water_absorb`, `rain_dance_only_starts_the_rain_against_dry_skin`, `sunny_day_does_not_activate_flash_fire`, `field_moves_do_not_activate_the_ability_of_the_foe` | `data/moves.ts:4503-4561,7679-7736,14684-14698,18423-18437`, `sim/battle-actions.ts:900-909` |
| `surf_still_heals_water_absorb` | `data/abilities.ts:5375-5388` |
| `self_targeted_moves_do_not_activate_the_ability_of_the_foe`, `burning_bulwark_does_not_activate_flash_fire` | `data/moves.ts:2023-2073,2267-2320,20965-20981` |
| `spikes_are_set_against_earth_eater`, `magic_bounce_still_reflects_spikes` | `data/moves.ts:17507-17538`, `data/abilities.ts:1133-1146,2438-2465` |
| `dive_charges_and_is_then_absorbed_by_water_absorb`, `solar_beam_charges_and_is_then_absorbed_by_sap_sipper`, `dig_charges_and_is_then_absorbed_by_earth_eater`, `moves_that_skip_the_charge_are_absorbed_at_once` | `data/moves.ts:3588-3631,3753-3800,17228-17263`, `data/abilities.ts:1133-1146,4024-4033,5375-5388` |
| `dig_charges_and_then_does_nothing_against_wonder_guard`, `meteor_beam_boosts_and_charges_against_wonder_guard` | `data/moves.ts:3588-3631,11749-11772`, `data/abilities.ts:5566-5584` |
| `stench_does_not_make_status_moves_flinch`, `toxic_chain_does_not_poison_with_status_moves` | `data/abilities.ts:4613-4627,5102-5110` |
| `status_moves_do_not_activate_damage_reactions`, `damaging_hits_still_activate_damage_reactions`, `a_hit_on_a_substitute_or_a_protect_does_not_activate_damage_reactions` | `data/abilities.ts:2250-2255,3772-3777,4477-4481,4569-4574,5430-5435`, `data/items.ts:58-74,756-772`, `sim/battle-actions.ts:1171-1191` |
| `will_o_wisp_does_not_activate_thermal_exchange`, `will_o_wisp_still_raises_the_defense_of_well_baked_body` | `data/abilities.ts:5002-5020,5471-5479` |
| `status_moves_do_not_consume_absorb_bulb_or_cell_battery`, `absorbed_hits_do_not_consume_absorb_bulb_or_cell_battery` | `data/items.ts:58-74,756-772`, `data/abilities.ts:2344-2352,5375-5388` |
| `a_hit_blocked_by_ice_face_still_consumes_cell_battery` | `data/abilities.ts:1979-1986`, `data/items.ts:756-772` |
| `failed_first_turn_moves_do_not_activate_stench_or_toxic_chain` | `data/abilities.ts:4613-4627,5102-5110`, `data/moves.ts:5102-5107,5488-5493` |

## tests/test_pivot_search.rs

| Function | Sources |
| --- | --- |
| `a_pivot_user_that_faints_to_rocky_helmet_finishes_the_turn_without_switching` | `data/items.ts:5327-5332`, `sim/pokemon.ts:1603-1608`, `sim/battle.ts:2924-2958` |
| `a_pivot_at_the_horizon_includes_the_pending_foe_action` | `sim/battle-actions.ts:1370-1372`, `sim/battle.ts:2954-2985` |
| `a_baton_pass_finishes_its_turn_with_the_residuals` | `sim/battle.ts:3019-3022,3081-3095`, `data/mods/gen2/scripts.ts:139` |

## tests/test_rampage.rs

| Function | Sources |
| --- | --- |
| `rampage_fatigue_restores_options_and_preserves_choice_band`, `rampage_failed_first_use_and_interrupted_second_use`, `sleep_talk_and_yawn_clear_rampage_without_fatigue`, `a_locked_user_that_cannot_hit_ends_the_rampage`, `the_lock_follows_the_rampage_move_that_was_used`, `a_locked_side_keeps_its_move_after_a_slow_pivot` | `data/conditions.ts:253-286`, `data/mods/gen4/moves.ts:1040-1056`, `data/abilities.ts:3145-3154`, `sim/pokemon.ts:1105-1108` |
| `locked_turns_spend_no_pp`, `a_rampage_called_by_sleep_talk_keeps_sleep_talk_as_the_last_move` | `sim/battle-actions.ts:336-349` |
| `a_forme_that_absorbs_the_hit_keeps_the_rampage` | `data/abilities.ts:970-978,1980-1987` |
| `losing_the_choice_item_during_a_rampage_leaves_no_disabled_move`, `a_traded_choice_item_keeps_no_old_lock_when_the_rampage_stops` | `data/conditions.ts:324-363`, `data/items.ts:971-1041` |
| `fatigue_still_confuses_a_user_paralyzed_after_its_confusion_ends`, `a_loafing_user_is_judged_after_the_foe_moved` | `data/conditions.ts:20-45,162-193,278-281` |
| `fatigue_uses_lum_berry_in_singles` | `data/conditions.ts:273-281`, `data/mods/gen4/conditions.ts:115-118`, `data/items.ts:3569-3577` |

## tests/test_timed_volatiles.rs

| Function | Sources |
| --- | --- |
| `a_finished_rampage_frees_both_slots`, `a_protected_rampage_locks_only_from_gen4_protect`, `sleep_talk_and_yawn_end_a_rampage_in_both_slots`, `a_rampage_without_a_target_ends`, `a_locked_slot_keeps_its_move_after_a_slow_pivot`, `a_rampage_into_immune_foes_ends_its_lock`, `a_paralyzed_slot_loses_its_rampage_without_fatigue` | `data/conditions.ts:253-286`, `data/mods/gen4/moves.ts:1040-1056` |
| `a_rampage_aimed_at_a_commanding_ally_ends` | `data/conditions.ts:830-848` |
| `a_dancer_copy_of_a_rampage_does_not_lock_the_dancer`, `a_dancer_keeps_its_action_and_moves_after_copying_a_rampage` | `sim/battle-actions.ts:353,403` |
| `a_nullified_rampage_ends_its_lock` | `data/abilities.ts:5566-5584`, `data/conditions.ts:273-277` |
| `a_forme_that_absorbs_the_hit_keeps_the_rampage_in_doubles` | `data/abilities.ts:970-978,1980-1987` |
| `fatigue_still_confuses_a_paralyzed_slot_after_its_confusion_ends` | `data/conditions.ts:20-45,162-193,278-281` |
| `fatigue_uses_lum_berry_in_either_slot` | `data/conditions.ts:273-281`, `data/mods/gen4/conditions.ts:115-118`, `data/items.ts:3569-3577` |
| `a_departed_source_prevents_retrapping_until_the_residual` | `data/conditions.ts:233-251`, `data/mods/gen5/conditions.ts:14-22`, `sim/pokemon.ts:2005-2007` |
| `a_traded_choice_item_keeps_no_old_lock_in_doubles` | `data/conditions.ts:324-363`, `data/items.ts:971-1041` |

## tests/test_singles_ability_modifiers.rs

| Function | Sources |
| --- | --- |
| `storm_drain_absorbs_only_from_gen5`, `lightning_rod_absorbs_only_from_gen5` | `data/abilities.ts:2344-2352,4647-4655`, `data/mods/gen4/abilities.ts:269-273,488-492` |
| `guts_and_toxic_boost_only_boost_physical_moves_and_champions_toxic_boost_doubles`, `flare_boost_and_solar_power_only_boost_special_moves_and_solar_power_uses_harsh_sun`, `battery_does_not_boost_its_holder_in_singles` | `data/abilities.ts:342-354,1330-1338,1771-1778,4397-4403,5090-5098`, `data/mods/champions/abilities.ts:118-124` |
| `psyshock_and_secret_sword_use_defense_modifiers_not_special_defense_modifiers` | `data/abilities.ts:384-396,1579-1586,1698-1705,2535-2542,3548-3565,3685-3702,4831-4843` |
| `dark_aura_and_fairy_aura_apply_once_from_either_side_and_invert_with_aura_break` | `data/abilities.ts:297-308,836-851,1267-1282`, `data/mods/gen7/abilities.ts:26-33` |
| `fainted_self_ko_user_does_not_apply_field_abilities_or_count_for_supreme_overlord` | `data/abilities.ts:384-396,836-851,1267-1282,4741-4763,4831-4843`, `sim/battle-actions.ts:568-585`, `sim/side.ts:392-405` |
| `neutralizing_gas_suppresses_abilities_on_either_side`, `neutralizing_gas_suppresses_priority_grounding_items_and_weather_abilities` | `sim/pokemon.ts:879-901`, `data/abilities.ts:543-562,1887-1896,2097-2115,2312-2318,2466-2477,2761-2772,2906-2933,3426-3437,4437-4453,4547-4559,5375-5388` |
| `neutralizing_gas_holder_still_suppresses_while_its_self_ko_move_hits` | `sim/pokemon.ts:879-901`, `data/abilities.ts:4684-4702`, `sim/battle-actions.ts:568-585,1039`, `sim/battle.ts:2578-2650` |
| `gastro_acid_suppresses_huge_power_flash_fire_and_poison_heal`, `poison_heal_and_magic_guard_take_poison_damage_under_neutralizing_gas` | `sim/pokemon.ts:879-901`, `data/moves.ts:6432-6466`, `data/abilities.ts:1342-1382,1887-1896,2466-2477,3332-3344` |
| `gastro_acid_suppresses_sticky_hold_against_magician` | `sim/pokemon.ts:879-901`, `data/abilities.ts:2478-2501,4633-4646` |
| `abilities_that_cannot_be_suppressed_stay_active_under_neutralizing_gas`, `gastro_acid_fails_against_abilities_that_cannot_be_suppressed` | `sim/pokemon.ts:882-884`, `data/moves.ts:6442-6445`, `data/abilities.ts:588-603,970-1016,2773-2779,4534-4546,5638-5657` |
| `neutralizing_gas_switching_out_restarts_the_foes_entry_ability`, `gastro_acid_on_the_neutralizing_gas_holder_restarts_the_foes_entry_ability`, `neutralizing_gas_holder_fainting_restarts_the_foes_entry_ability` | `data/abilities.ts:1017-1035,1088-1097,2194-2213,2934-2965`, `data/moves.ts:6451-6457`, `sim/battle-actions.ts:99-121`, `sim/battle.ts:2578-2650`, `sim/side.ts:392-405` |
| `neutralizing_gas_holder_knocked_out_by_hazards_restarts_the_foes_entry_ability` | `data/abilities.ts:1088-1097,2907-2965`, `sim/battle-actions.ts:228-237`, `sim/battle.ts:2578-2650` |
| `neutralizing_gas_leaving_does_not_reapply_an_active_entry_volatile` | `data/abilities.ts:2934-2965`, `sim/pokemon.ts:2005-2008` |
| `neutralizing_gas_leaving_restarts_a_running_slow_start_without_reapplying_it` | `data/abilities.ts:2934-2965,4312-4316` |
| `memento_from_a_neutralizing_gas_holder_ignores_the_targets_ability` | `data/moves.ts:11630-11644`, `sim/battle-actions.ts:1346`, `sim/pokemon.ts:879-901` |
| `neutralizing_gas_holder_knocked_out_by_hazards_in_a_double_replacement_restarts_once` | `data/abilities.ts:2906-2965,4312-4316`, `sim/battle.ts:499-585` |
| `neutralizing_gas_holder_fainting_restarts_the_foes_entry_ability_in_every_branch` | `data/abilities.ts:2934-2965`, `sim/battle.ts:2578-2650` |
| `neutralizing_gas_entering_ends_slow_start_and_strong_weather` | `data/abilities.ts:946-969,2909-2933,4312-4347` |
| `trace_does_not_copy_a_suppressed_neutralizing_gas` | `data/abilities.ts:2966,5130-5154` |
| `supreme_overlord_keeps_the_count_it_had_when_it_switched_in` | `data/abilities.ts:4741-4766`, `sim/battle.ts:2618` |

## tests/test_faint_replacement_residuals.rs

| Function | Sources |
| --- | --- |
| `move_ko_defers_residuals_until_the_replacement` | `sim/battle.ts:2656-2667,2918-2928,3019-3028`, `data/mods/gen2/scripts.ts:139`, `data/mods/gen2/conditions.ts:197-214`, `data/mods/gen4/conditions.ts:55-59,152-155`, `data/mods/gen4/moves.ts:737-744`, `data/mods/gen4/items.ts:233-237`, `data/conditions.ts:659-672`, `data/items.ts:3360-3362` |
| `double_replacement_after_residual_kos_only_switches`, `double_replacement_after_move_kos_finishes_the_turn_once` | `sim/battle.ts:2656-2667,2869-2875,2918-2928,3019-3028,3081-3095` |
| `pending_residuals_survive_state_text_and_entry_kos`, `searches_replay_and_finish_the_pending_turn` | `sim/battle.ts:2918-2928,3019-3028,3081-3095`, `sim/battle-actions.ts:195-203`, `data/mods/gen4/moves.ts:1268-1274` |

## tests/test_switch_order.rs

| Function | Sources |
| --- | --- |
| File level | `sim/battle-queue.ts:177-183`, `sim/battle-actions.ts:195-237`, `sim/battle.ts:419-425,464-471,523-528,967-1031,2731`, `sim/pokemon.ts:662-669`, `data/mods/gen4/scripts.ts:6` |
| `replacement_protosynthesis_waits_for_the_sun_of_a_slower_replacement` | `data/abilities.ts:3514-3530` |
| `white_herb_of_the_leaving_pokemon_reacts_to_the_faster_switch` | `data/items.ts:7718-7726` |
| `pursuit_terastallizes_only_its_user`, `end_of_turn_after_pursuit_starts_with_the_pursuer_on_a_speed_tie` | `data/moves.ts:14378-14385`, `sim/battle.ts:419-425` |

## tests/test_stance_change.rs

| Function | Sources |
| --- | --- |
| `stance_change_shadow_ball_switches_to_blade_and_exposes_blade_defenses`, `stance_change_kings_shield_returns_to_shield_and_swords_dance_keeps_forme`, `stance_change_kings_shield_still_reverts_when_consecutive_protect_fails`, `stance_change_status_blocking_order_by_generation`, `stance_change_reverts_to_shield_on_switch_out`, `transformed_pokemon_does_not_trigger_stance_change`, `stance_change_doubles_both_slots_ally_hit_suppression_and_switch_out`, `stance_change_doubles_status_order_and_transformed_user` | `data/abilities.ts:4534-4545`, `data/mods/gen6/abilities.ts:87-97`, `data/pokedex.ts:12803-12834`, `data/mods/gen7/pokedex.ts:182-189`, `data/moves.ts:9924-9926`, `sim/battle-actions.ts:312,503`, `sim/pokemon.ts:1581`, `data/mods/champions/scripts.ts:229,348` |
