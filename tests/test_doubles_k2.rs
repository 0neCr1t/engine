#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
use poke_engine::engine::items::Items;
#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
use poke_engine::engine::state::Terrain;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
use poke_engine::instruction::{
    BoostInstruction, ChangeStatusInstruction, DamageInstruction, HealInstruction,
};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, LastUsedMove, PokemonIndex, PokemonMoveIndex, PokemonType,
    SideReference, State, VolatileStatusDurations,
};
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
use poke_engine::state::{PokemonBoostableStat, PokemonStatus};
#[cfg(any(feature = "gen9", feature = "champions"))]
use poke_engine::{decision::get_all_side_options, pokemon::PokemonName, state::PokemonIndex::P2};

use PokemonIndex::{P0, P1};
use PokemonMoveIndex::M0;
use SideReference::{SideOne as A, SideTwo as B};
use SlotTarget::Foe;
#[cfg(not(feature = "gen4"))]
use SlotTarget::Own;

const PASS: SlotChoice = SlotChoice::NONE;
const SELF: SlotChoice = action(SlotTarget::None);

const fn action(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(M0),
        target,
    }
}

fn battle() -> State {
    let mut state = State::default();
    for (side, speeds) in [
        (&mut state.side_one, [180, 90]),
        (&mut state.side_two, [140, 110]),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            side.pokemon[index].hp = 0;
        }
        for (index, speed) in [(P0, speeds[0]), (P1, speeds[1])] {
            let mon = &mut side.pokemon[index];
            mon.level = 50;
            mon.maxhp = 200;
            mon.hp = 200;
            mon.speed = speed;
            mon.ability = Abilities::NONE;
            mon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
            mon.base_types = mon.types;
        }
    }
    state
}

fn moves(state: &mut State, a: [Choices; 2], b: [Choices; 2]) {
    for (side, choices) in [(A, a), (B, b)] {
        for (index, choice) in [P0, P1].iter().zip(choices.iter()) {
            let pokemon = &mut state.get_side(&side).pokemon[*index];
            pokemon.replace_move(M0, *choice);
            pokemon.moves[&M0].pp = 12;
        }
    }
}

fn simulate(state: &State, a: SideAction, b: SideAction) -> Vec<(StateInstructions, State)> {
    state.validate().unwrap();
    let mut work = state.clone();
    let before = format!("{work:?}");
    let out = generate_instructions_from_side_actions(&mut work, &a, &b, false);
    assert_eq!(before, format!("{work:?}"));
    let mass = out.iter().map(|ins| ins.percentage as f64).sum::<f64>();
    assert!((mass - 100.0).abs() < 0.001, "probability mass {}", mass);
    out.into_iter()
        .map(|ins| {
            work.apply_instructions(&ins.instruction_list);
            let after = work.clone();
            after.validate().unwrap();
            work.reverse_instructions(&ins.instruction_list);
            assert_eq!(before, format!("{work:?}"));
            (ins, after)
        })
        .collect()
}

#[test]
fn follow_me_deflects_an_enemy_move_and_spotlight_has_precedence() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::WATERGUN, Choices::SPOTLIGHT],
        [Choices::NONE, Choices::FOLLOWME],
    );
    for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, SELF]) {
        assert_eq!(after.side_two.pokemon[P0].hp, 200);
        assert!(after.side_two.pokemon[P1].hp < 200);
        assert!(!after
            .side_two
            .slot_b
            .unwrap()
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FOLLOWME));
    }
    state.side_one.pokemon[P1].speed = 160;
    for (_, after) in simulate(&state, [action(Foe(1)), action(Foe(0))], [PASS, SELF]) {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_two.pokemon[P1].hp, 200);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn rage_powder_respects_grass_and_overcoat_since_gen6() {
    for (kind, ability) in [
        (PokemonType::GRASS, Abilities::NONE),
        (PokemonType::NORMAL, Abilities::OVERCOAT),
        (PokemonType::NORMAL, Abilities::NONE),
    ] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::WATERGUN, Choices::NONE],
            [Choices::NONE, Choices::RAGEPOWDER],
        );
        state.side_one.pokemon[P0].types.0 = kind;
        state.side_one.pokemon[P0].ability = ability;
        let redirected =
            cfg!(feature = "gen5") || (kind == PokemonType::NORMAL && ability == Abilities::NONE);
        for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, SELF]) {
            assert_eq!(after.side_two.pokemon[P0].hp == 200, redirected);
            assert_eq!(after.side_two.pokemon[P1].hp < 200, redirected);
        }
    }
}

#[test]
fn typed_redirection_includes_allies_and_gen4_only_redirects() {
    for (move_id, ability) in [
        (Choices::SHOCKWAVE, Abilities::LIGHTNINGROD),
        (Choices::WATERGUN, Abilities::STORMDRAIN),
    ] {
        let mut state = battle();
        moves(&mut state, [move_id, Choices::NONE], [Choices::NONE; 2]);
        state.side_one.pokemon[P1].ability = ability;
        state.side_two.pokemon[P1].ability = ability;
        state.side_one.pokemon[P1].speed = 150;
        for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS; 2]) {
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
            assert_eq!(after.side_two.pokemon[P1].hp, 200);
            assert_eq!(after.side_one.pokemon[P1].hp < 200, cfg!(feature = "gen4"));
            assert_eq!(
                after.side_one.slot_b.unwrap().special_attack_boost,
                i8::from(!cfg!(feature = "gen4"))
            );
        }
    }
}

#[test]
fn trick_room_reverses_redirector_speed_order() {
    for active in [false, true] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::WATERGUN, Choices::NONE],
            [Choices::FOLLOWME, Choices::FOLLOWME],
        );
        state.trick_room.active = active;
        state.trick_room.turns_remaining = if active { 3 } else { 0 };
        state.side_two.pokemon[P0].speed = 150;
        state.side_two.pokemon[P1].speed = 70;
        let branches = simulate(&state, [action(Foe(0)), PASS], [SELF, SELF]);
        assert!(!branches.is_empty());
        for (_, after) in branches {
            assert_eq!(after.side_two.pokemon[P0].hp < 200, !active);
            assert_eq!(after.side_two.pokemon[P1].hp < 200, active);
        }
    }

    for (move_id, ability) in [
        (Choices::SHOCKWAVE, Abilities::LIGHTNINGROD),
        (Choices::WATERGUN, Abilities::STORMDRAIN),
    ] {
        for active in [false, true] {
            let mut state = battle();
            moves(&mut state, [move_id, Choices::NONE], [Choices::NONE; 2]);
            state.trick_room.active = active;
            state.trick_room.turns_remaining = if active { 3 } else { 0 };
            state.side_two.pokemon[P0].ability = ability;
            state.side_two.pokemon[P0].speed = 150;
            state.side_two.pokemon[P1].ability = ability;
            state.side_two.pokemon[P1].speed = 70;
            let branches = simulate(&state, [action(Foe(0)), PASS], [PASS; 2]);
            assert!(!branches.is_empty());
            for (_, after) in branches {
                if cfg!(feature = "gen4") {
                    assert_eq!(after.side_two.pokemon[P0].hp < 200, !active);
                    assert_eq!(after.side_two.pokemon[P1].hp < 200, active);
                } else {
                    assert_eq!(after.side_two.special_attack_boost, i8::from(!active));
                    assert_eq!(
                        after.side_two.slot_b.as_ref().unwrap().special_attack_boost,
                        i8::from(active)
                    );
                }
            }
        }
    }
}

#[test]
fn equal_speed_redirectors_share_probability() {
    for active in [false, true] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::WATERGUN, Choices::NONE],
            [Choices::NONE; 2],
        );
        state.trick_room.active = active;
        state.trick_room.turns_remaining = if active { 3 } else { 0 };
        for side in [&mut state.side_one, &mut state.side_two] {
            side.pokemon[P1].ability = Abilities::STORMDRAIN;
            side.pokemon[P1].speed = 100;
        }
        let branches = simulate(&state, [action(Foe(0)), PASS], [PASS; 2]);
        assert_eq!(branches.len(), 2);
        let mut receivers = [false; 2];
        for (branch, after) in branches {
            assert_eq!(branch.percentage, 50.0);
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
            let received = [&after.side_one, &after.side_two].map(|side| {
                if cfg!(feature = "gen4") {
                    side.pokemon[P1].hp < 200
                } else {
                    side.slot_b.as_ref().unwrap().special_attack_boost == 1
                }
            });
            assert_ne!(received[0], received[1]);
            receivers[usize::from(received[1])] = true;
        }
        assert_eq!(receivers, [true; 2]);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn stalwart_propeller_tail_and_snipe_shot_bypass_follow_me() {
    for (ability, move_id) in [
        (Abilities::STALWART, Choices::WATERGUN),
        (Abilities::PROPELLERTAIL, Choices::WATERGUN),
        (Abilities::NONE, Choices::SNIPESHOT),
    ] {
        let mut state = battle();
        moves(
            &mut state,
            [move_id, Choices::NONE],
            [Choices::NONE, Choices::FOLLOWME],
        );
        state.side_one.pokemon[P0].ability = ability;
        for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, SELF]) {
            assert!(after.side_two.pokemon[P0].hp < 200);
            assert_eq!(after.side_two.pokemon[P1].hp, 200);
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn wide_guard_blocks_ally_spread_and_rolls_only_in_gen5() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SURF, Choices::WIDEGUARD],
        [Choices::NONE, Choices::SURF],
    );
    state.side_one.slot_b.as_mut().unwrap().protect = 1;
    let branches = simulate(&state, [SELF, SELF], [PASS, SELF]);
    let safe_mass = branches
        .iter()
        .filter(|(_, s)| s.side_one.pokemon[P0].hp == 200 && s.side_one.pokemon[P1].hp == 200)
        .map(|(ins, _)| ins.percentage)
        .sum::<f32>();
    assert!((safe_mass - if cfg!(feature = "gen5") { 50.0 } else { 100.0 }).abs() < 0.01);
    for (_, after) in branches {
        assert_eq!(after.side_one.side_conditions.wide_guard, 0);
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert!(after.side_two.pokemon[P1].hp < 200);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn quick_guard_sees_prankster_after_gen5_and_blocks_quick_attack() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::NONE, Choices::QUICKGUARD],
        [Choices::TAUNT, Choices::QUICKATTACK],
    );
    state.side_two.pokemon[P0].ability = Abilities::PRANKSTER;
    for (_, after) in simulate(&state, [PASS, SELF], [action(Foe(0)), action(Foe(1))]) {
        assert_eq!(after.side_one.pokemon[P1].hp, 200);
        assert_eq!(
            after
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT),
            cfg!(feature = "gen5")
        );
        assert_eq!(after.side_one.side_conditions.quick_guard, 0);
    }
}

#[cfg(any(feature = "gen6", feature = "gen7", feature = "gen8"))]
#[test]
fn crafty_shield_blocks_status_and_mat_block_requires_the_first_action() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::CRAFTYSHIELD, Choices::NONE],
        [Choices::TAUNT, Choices::AERIALACE],
    );
    for (_, after) in simulate(&state, [SELF, PASS], [action(Foe(1)), action(Foe(1))]) {
        assert!(!after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT));
        assert!(after.side_one.pokemon[P1].hp < 200);
    }
    moves(
        &mut state,
        [Choices::MATBLOCK, Choices::NONE],
        [Choices::TAUNT, Choices::AERIALACE],
    );
    for (_, after) in simulate(&state, [SELF, PASS], [action(Foe(1)), action(Foe(1))]) {
        assert_eq!(after.side_one.pokemon[P1].hp, 200);
        assert!(after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT));
        for (_, next) in simulate(&after, [SELF, PASS], [PASS, action(Foe(1))]) {
            assert!(next.side_one.pokemon[P1].hp < 200);
        }
    }
}

#[test]
fn protect_family_shares_per_slot_stall_and_a_failed_roll_spends_pp() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::PROTECT, Choices::DETECT],
        [Choices::AERIALACE; 2],
    );
    state.side_one.side_conditions.protect = 1;
    let branches = simulate(&state, [SELF, SELF], [action(Foe(0)), action(Foe(1))]);
    let protected = branches
        .iter()
        .filter(|(_, s)| s.side_one.pokemon[P0].hp == 200)
        .map(|(ins, _)| ins.percentage)
        .sum::<f32>();
    let expected = if cfg!(any(feature = "gen4", feature = "gen5")) {
        50.0
    } else {
        100.0 / 3.0
    };
    assert!((protected - expected).abs() < 0.01);
    for (_, after) in branches {
        assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, 11);
        assert_eq!(after.side_one.pokemon[P1].hp, 200);
        assert_eq!(after.side_one.slot_b.unwrap().protect, 1);
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn slot_shields_use_the_correct_status_filter_and_contact_effect() {
    for (shield, status_blocks, reaction) in [
        (Choices::SPIKYSHIELD, true, (0, 0, 0, 175)),
        (Choices::BANEFULBUNKER, true, (0, 0, 0, 175)),
        (
            Choices::BURNINGBULWARK,
            false,
            (0, 0, 0, if cfg!(feature = "gen6") { 175 } else { 188 }),
        ),
        (
            Choices::KINGSSHIELD,
            false,
            (
                if cfg!(any(feature = "gen6", feature = "gen7")) {
                    -2
                } else {
                    -1
                },
                0,
                0,
                200,
            ),
        ),
        (Choices::SILKTRAP, false, (0, 0, -1, 200)),
        (Choices::OBSTRUCT, false, (0, -2, 0, 200)),
    ] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::AERIALACE, Choices::TAUNT],
            [shield, Choices::NONE],
        );
        for (_, after) in simulate(&state, [action(Foe(0)), action(Foe(0))], [SELF, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].hp, 200, "{shield:?}");
            assert_eq!(
                after
                    .side_two
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TAUNT),
                !status_blocks,
                "{shield:?}"
            );
            assert_eq!(
                (
                    after.side_one.attack_boost,
                    after.side_one.defense_boost,
                    after.side_one.speed_boost,
                    after.side_one.pokemon[P0].hp
                ),
                reaction,
                "{shield:?}"
            );
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn a_crash_move_takes_the_effect_of_the_shield_before_the_crash_in_doubles() {
    let kings_shield_drop = if cfg!(any(feature = "gen6", feature = "gen7")) {
        -2
    } else {
        -1
    };
    let shield_damage = Instruction::Heal(HealInstruction {
        side_ref: A,
        heal_amount: -25,
    });
    let boost = |stat, amount| {
        Instruction::Boost(BoostInstruction {
            side_ref: A,
            stat,
            amount,
        })
    };
    let status = |new_status| {
        Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: A,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status,
        })
    };
    let burn_damage = if cfg!(feature = "gen6") { 25 } else { 12 };
    for (shield, effect, residual_damage) in [
        (Choices::PROTECT, None, None),
        (Choices::DETECT, None, None),
        (Choices::SPIKYSHIELD, Some(shield_damage), None),
        (
            Choices::BANEFULBUNKER,
            Some(status(PokemonStatus::POISON)),
            Some(25),
        ),
        (
            Choices::BURNINGBULWARK,
            Some(status(PokemonStatus::BURN)),
            Some(burn_damage),
        ),
        (
            Choices::KINGSSHIELD,
            Some(boost(PokemonBoostableStat::Attack, kings_shield_drop)),
            None,
        ),
        (
            Choices::OBSTRUCT,
            Some(boost(PokemonBoostableStat::Defense, -2)),
            None,
        ),
        (
            Choices::SILKTRAP,
            Some(boost(PokemonBoostableStat::Speed, -1)),
            None,
        ),
    ] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::HIGHJUMPKICK, Choices::NONE],
            [shield, Choices::NONE],
        );

        let branches = simulate(&state, [action(Foe(0)), PASS], [SELF, PASS]);

        let mut expected = effect.into_iter().collect::<Vec<_>>();
        expected.extend(
            std::iter::once(100)
                .chain(residual_damage)
                .map(|damage_amount| {
                    Instruction::Damage(DamageInstruction {
                        side_ref: A,
                        damage_amount,
                    })
                }),
        );
        for (branch, _) in branches {
            let effects = branch
                .instruction_list
                .into_iter()
                .filter(|instruction| {
                    matches!(
                        instruction,
                        Instruction::Heal(_)
                            | Instruction::Boost(_)
                            | Instruction::ChangeStatus(_)
                            | Instruction::Damage(_)
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(effects, expected, "{shield:?}");
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn slot_shields_only_punish_contact_moves_that_reach_them() {
    use poke_engine::engine::state::{Terrain, Weather};

    for (attack, terrain, weather, reaches) in [
        (Choices::STEELROLLER, Terrain::NONE, Weather::NONE, false),
        (Choices::FIREPUNCH, Terrain::NONE, Weather::HEAVYRAIN, false),
        (Choices::AQUAJET, Terrain::NONE, Weather::HARSHSUN, false),
        (
            Choices::STEELROLLER,
            Terrain::ELECTRICTERRAIN,
            Weather::NONE,
            true,
        ),
        (Choices::FIREPUNCH, Terrain::NONE, Weather::HARSHSUN, true),
        (Choices::AQUAJET, Terrain::NONE, Weather::HEAVYRAIN, true),
    ] {
        for shield in [
            Choices::KINGSSHIELD,
            Choices::OBSTRUCT,
            Choices::SPIKYSHIELD,
            Choices::BANEFULBUNKER,
            Choices::BURNINGBULWARK,
            Choices::SILKTRAP,
        ] {
            let mut state = battle();
            moves(&mut state, [attack, Choices::NONE], [shield, Choices::NONE]);
            state.terrain.terrain_type = terrain;
            state.terrain.turns_remaining = if terrain == Terrain::NONE { 0 } else { 5 };
            state.weather.weather_type = weather;

            let attacked = simulate(&state, [action(Foe(0)), PASS], [SELF, PASS]);

            for (_, after) in &attacked {
                let side = &after.side_one;
                let attacker = &side.pokemon[P0];
                let untouched = (0, 0, 0, 200, PokemonStatus::NONE)
                    == (
                        side.attack_boost,
                        side.defense_boost,
                        side.speed_boost,
                        attacker.hp,
                        attacker.status,
                    );
                assert_eq!(untouched, !reaches, "{attack:?} into {shield:?}");
            }
            if !reaches {
                let mut splashing = state.clone();
                splashing.side_one.pokemon[P0].replace_move(M0, Choices::SPLASH);
                let idle = simulate(&splashing, [SELF, PASS], [SELF, PASS]);
                let without_pp = |branches: &[(StateInstructions, State)]| {
                    branches
                        .iter()
                        .map(|(branch, _)| {
                            let mut effects = branch.instruction_list.clone();
                            effects.retain(|ins| !matches!(ins, Instruction::DecrementPP(_)));
                            (branch.percentage, effects)
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    without_pp(&attacked),
                    without_pp(&idle),
                    "{attack:?} into {shield:?}"
                );
            }
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn an_older_text_that_holds_protect_for_obstruct_still_lowers_defense() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::OBSTRUCT, Choices::NONE],
    );
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::PROTECT);
    state.side_two.last_used_move = LastUsedMove::Move(M0);
    let state = State::try_deserialize(&state.serialize()).unwrap();

    let branches = simulate(&state, [action(Foe(0)), PASS], [PASS, PASS]);

    for (_, after) in branches {
        assert_eq!(after.side_two.pokemon[P0].hp, 200);
        assert_eq!(after.side_one.defense_boost, -2);
    }
}

fn assert_field_clear_is_blocked(attack: Choices, guard: Choices, target: SlotChoice) {
    let mut state = battle();
    moves(&mut state, [attack, Choices::NONE], [guard, Choices::NONE]);
    state.side_two.pokemon[P1].hp = 0;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.side_conditions.stealth_rock = 1;
        side.side_conditions.spikes = 2;
    }

    let branches = simulate(&state, [target, PASS], [SELF, PASS]);

    for (_, after) in branches {
        for side in [&after.side_one, &after.side_two] {
            assert_eq!(side.side_conditions.stealth_rock, 1, "{attack:?} {guard:?}");
            assert_eq!(side.side_conditions.spikes, 2, "{attack:?} {guard:?}");
        }
    }
}

#[test]
fn a_protected_target_keeps_the_field_effects() {
    for (attack, target) in [
        (Choices::RAPIDSPIN, action(Foe(0))),
        (Choices::MORTALSPIN, SELF),
        (Choices::DEFOG, action(Foe(0))),
    ] {
        assert_field_clear_is_blocked(attack, Choices::PROTECT, target);
    }
}

#[cfg(any(feature = "gen6", feature = "gen7", feature = "gen8"))]
#[test]
fn crafty_shield_stops_defog() {
    assert_field_clear_is_blocked(Choices::DEFOG, Choices::CRAFTYSHIELD, action(Foe(0)));
}

#[test]
fn feint_breaks_a_slot_shield_and_the_enemy_side_guard() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::FEINT, Choices::SURF],
        [Choices::PROTECT, Choices::WIDEGUARD],
    );
    for (_, after) in simulate(&state, [action(Foe(0)), SELF], [SELF, SELF]) {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert!(after.side_two.pokemon[P1].hp < 200);
        assert_eq!(after.side_two.side_conditions.wide_guard, 0);
        assert_eq!(
            after.side_two.side_conditions.protect,
            i8::from(cfg!(any(feature = "gen4", feature = "gen5")))
        );
    }
    if cfg!(feature = "gen4") {
        for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS; 2]) {
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
        }
    }
}

#[test]
fn duration_codec_reads_optional_ally_switch_streak_and_move_target() {
    for (encoded, streak, target) in [
        ("0;0;0;0;0;0", 0, SlotTarget::None),
        ("0;0;0;0;0;0;-3", -3, SlotTarget::None),
        ("0;0;0;0;0;0;3;-2", 3, SlotTarget::Own(1)),
    ] {
        let durations = VolatileStatusDurations::deserialize(encoded);
        assert_eq!(durations.ally_switch_streak, streak);
        assert_eq!(durations.last_move_target, target);
        assert_eq!(durations.serialize(), encoded);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn guard_bypass_does_not_remove_protect_for_the_next_attacker() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE; 2],
        [Choices::PROTECT, Choices::NONE],
    );
    let abilities = if cfg!(feature = "champions") {
        vec![Abilities::UNSEENFIST, Abilities::PIERCINGDRILL]
    } else {
        vec![Abilities::UNSEENFIST]
    };
    for ability in abilities {
        state.side_one.pokemon[P0].ability = ability;
        let full = 200
            - simulate(&state, [action(Foe(0)), PASS], [PASS; 2])[0]
                .1
                .side_two
                .pokemon[P0]
                .hp;
        for (_, after) in simulate(&state, [action(Foe(0)), action(Foe(0))], [SELF, PASS]) {
            let damage = 200 - after.side_two.pokemon[P0].hp;
            if cfg!(feature = "champions") {
                assert!((damage * 4 - full).abs() <= 4);
            } else {
                assert_eq!(damage, full);
            }
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn ally_only_boost_fails_when_ally_switch_moves_the_user_into_the_target() {
    use poke_engine::engine::state::SlotTarget;

    let boost = if cfg!(any(feature = "gen6", feature = "gen7")) {
        Choices::AROMATICMIST
    } else {
        Choices::COACHING
    };

    for (pair, actions, expected_slot0) in [
        (
            [Choices::ALLYSWITCH, boost],
            [SELF, action(SlotTarget::Own(0))],
            P1,
        ),
        (
            [boost, Choices::ALLYSWITCH],
            [action(SlotTarget::Own(1)), SELF],
            P1,
        ),
    ] {
        let mut state = battle();
        moves(&mut state, pair, [Choices::NONE; 2]);
        let branches = simulate(&state, actions, [PASS; 2]);
        assert!(!branches.is_empty());
        for (_, after) in branches {
            assert_eq!(after.side_one.active_index, expected_slot0);
            assert_eq!(after.side_one.attack_boost, 0);
            assert_eq!(after.side_one.defense_boost, 0);
            assert_eq!(after.side_one.special_defense_boost, 0);
            let slot_b = after.side_one.slot_b.as_ref().unwrap();
            assert_eq!(slot_b.attack_boost, 0);
            assert_eq!(slot_b.defense_boost, 0);
            assert_eq!(slot_b.special_defense_boost, 0);
        }
    }

    let sum_boosts = |s: &poke_engine::state::Side| {
        s.attack_boost
            + s.defense_boost
            + s.special_attack_boost
            + s.special_defense_boost
            + s.speed_boost
            + s.accuracy_boost
            + s.evasion_boost
    };
    let sum_slot_b_boosts = |s: &poke_engine::state::Side| {
        let b = s.slot_b.as_ref().unwrap();
        b.attack_boost
            + b.defense_boost
            + b.special_attack_boost
            + b.special_defense_boost
            + b.speed_boost
            + b.accuracy_boost
            + b.evasion_boost
    };

    for (actions, boost_on_slot0) in [
        ([action(SlotTarget::Own(0)), PASS], true),
        ([action(SlotTarget::Own(1)), PASS], false),
        ([action(SlotTarget::Own(1)), SELF], false),
    ] {
        let mut state = battle();
        let partner_move = if actions[1] == SELF {
            Choices::ALLYSWITCH
        } else {
            Choices::NONE
        };
        moves(
            &mut state,
            [Choices::ACUPRESSURE, partner_move],
            [Choices::NONE; 2],
        );
        let branches = simulate(&state, actions, [PASS; 2]);
        assert!(!branches.is_empty());
        for (_, after) in branches {
            let slot0_total = sum_boosts(&after.side_one);
            let slot1_total = sum_slot_b_boosts(&after.side_one);
            if boost_on_slot0 {
                assert_eq!(slot0_total, 2);
                assert_eq!(slot1_total, 0);
            } else {
                assert_eq!(slot0_total, 0);
                assert_eq!(slot1_total, 2);
            }
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn ally_switch_moves_actors_and_attack_targets_but_leaves_wish_in_place() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::ALLYSWITCH, Choices::AERIALACE],
        [Choices::AERIALACE, Choices::NONE],
    );
    state.side_one.wish = (2, 50);
    state.side_one.future_sight = (2, P1);
    for (_, after) in simulate(&state, [SELF, action(Foe(0))], [action(Foe(0)), PASS]) {
        assert_eq!(after.side_one.active_index, P1);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().active_index, P0);
        assert_eq!(after.side_one.pokemon[P0].hp, 200);
        assert!(after.side_one.pokemon[P1].hp < 200);
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_one.wish, (1, 50));
        assert_eq!(after.side_one.future_sight, (1, P1));
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().wish, (0, 0));

        let branches = simulate(&after, [PASS, SELF], [action(Foe(1)), PASS]);
        let swapped_back = branches
            .iter()
            .filter(|(_, s)| s.side_one.active_index == P0)
            .map(|(ins, _)| ins.percentage)
            .sum::<f32>();
        let expected = if cfg!(any(feature = "gen9", feature = "champions")) {
            100.0 / 3.0
        } else {
            100.0
        };
        assert!((swapped_back - expected).abs() < 0.01);
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn ally_switch_streak_follows_the_user_and_resets_after_a_failed_roll() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::ALLYSWITCH, Choices::NONE],
        [Choices::NONE, Choices::NONE],
    );
    let mut branches = simulate(&state, [SELF, PASS], [PASS, PASS]);
    assert_eq!(branches.len(), 1);
    let (_, after_first) = branches.pop().unwrap();
    assert_eq!(after_first.side_one.active_index, P1);
    let encoded = after_first.serialize();
    let after_first = State::try_deserialize(&encoded).unwrap();
    assert_eq!(after_first.serialize(), encoded);

    let mut after_success = None;
    for (ins, after_second) in simulate(&after_first, [PASS, SELF], [PASS, PASS]) {
        if after_second.side_one.active_index == P0 {
            assert!((ins.percentage - 100.0 / 3.0).abs() < 0.001);
            after_success = Some(after_second);
        } else {
            assert!((ins.percentage - 200.0 / 3.0).abs() < 0.001);
            let retry = simulate(&after_second, [PASS, SELF], [PASS, PASS]);
            assert_eq!(retry.len(), 1);
            assert_eq!(retry[0].1.side_one.active_index, P0);
        }
    }
    let branches = simulate(&after_success.unwrap(), [SELF, PASS], [PASS, PASS]);
    let chance = branches
        .iter()
        .filter(|(_, s)| s.side_one.active_index == P1)
        .map(|(ins, _)| ins.percentage)
        .sum::<f32>();
    assert!((chance - 100.0 / 9.0).abs() < 0.001);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn after_you_and_quash_change_the_order_of_pending_actions() {
    for (queued, target) in [(Choices::AFTERYOU, Own(1)), (Choices::QUASH, Foe(0))] {
        let mut state = battle();
        moves(
            &mut state,
            [queued, Choices::AERIALACE],
            [Choices::AERIALACE, Choices::NONE],
        );
        state.side_two.pokemon[P0].hp = 1;
        for (_, after) in simulate(
            &state,
            [action(target), action(Foe(0))],
            [action(Foe(1)), PASS],
        ) {
            assert_eq!(after.side_two.pokemon[P0].hp, 0);
            assert_eq!(after.side_one.pokemon[P1].hp, 200);
            assert_eq!(after.side_two.pokemon[P0].moves[&M0].pp, 12);
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn multiple_quashed_actions_follow_the_generation_queue_order() {
    let mut state = battle();
    moves(&mut state, [Choices::QUASH; 2], [Choices::AERIALACE; 2]);
    state.side_one.pokemon[P1].speed = 160;
    state.side_two.pokemon[P0].speed = 70;
    state.side_two.pokemon[P1].speed = 100;
    let expected = if cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    )) {
        P1
    } else {
        P0
    };
    for (ins, _) in simulate(
        &state,
        [action(Foe(0)), action(Foe(1))],
        [action(Foe(0)), action(Foe(1))],
    ) {
        let mut work = state.clone();
        let first = ins.instruction_list.iter().find_map(|instruction| {
            if matches!(instruction, Instruction::Damage(hit) if hit.side_ref == A) {
                return Some(work.side_one.active_index);
            }
            work.apply_one_instruction(instruction);
            None
        });
        assert_eq!(first, Some(expected));
    }
}

#[cfg(not(feature = "gen4"))]
fn saved_quash(state: &State) -> Vec<(SideReference, usize)> {
    [(A, &state.side_one), (B, &state.side_two)]
        .iter()
        .flat_map(|(reference, side)| {
            let second = &side.slot_b.as_ref().unwrap().volatile_statuses;
            [&side.volatile_statuses, second]
                .iter()
                .enumerate()
                .filter(|(_, statuses)| statuses.contains(&PokemonVolatileStatus::SAVEDQUASH))
                .map(|(slot, _)| (*reference, slot))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(not(feature = "gen4"))]
const fn switch(index: PokemonIndex) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Switch(index),
        target: SlotTarget::None,
    }
}

#[cfg(not(feature = "gen4"))]
fn pause_with_quash_pending(quashed: usize) -> State {
    use PokemonIndex::P2;

    let mut state = battle();
    let pivot = 1 - quashed;
    let mut foes = [Choices::AERIALACE; 2];
    foes[pivot] = Choices::UTURN;
    moves(&mut state, [Choices::QUASH, Choices::AERIALACE], foes);
    state.side_one.pokemon[P0].speed = 190;
    state.side_one.pokemon[P1].speed = 60;
    state.side_two.pokemon[[P0, P1][pivot]].speed = 150;
    state.side_two.pokemon[[P0, P1][quashed]].speed = 100;
    state.side_two.pokemon[[P0, P1][quashed]].hp = 1;
    state.side_two.pokemon[P2] = state.side_two.pokemon[[P0, P1][pivot]].clone();
    let mut foe_actions = [action(Foe(1)); 2];
    foe_actions[pivot] = action(Foe(0));
    let mut paused = simulate(
        &state,
        [action(Foe(quashed)), action(Foe(quashed))],
        foe_actions,
    );
    assert_eq!(paused.len(), 1);
    paused.pop().unwrap().1
}

#[cfg(not(feature = "gen4"))]
#[test]
fn quash_survives_a_serialized_pivot() {
    use PokemonIndex::P2;

    for quashed in 0..2 {
        let paused = pause_with_quash_pending(quashed);
        assert_eq!(saved_quash(&paused), [(B, quashed)]);
        let encoded = paused.serialize();
        let loaded = State::try_deserialize(&encoded).unwrap();
        assert_eq!(loaded.serialize(), encoded);
        let mut foe_switch = [PASS; 2];
        foe_switch[1 - quashed] = switch(P2);
        let direct = simulate(&paused, [PASS; 2], foe_switch);
        let reloaded = simulate(&loaded, [PASS; 2], foe_switch);
        assert_eq!(direct.len(), 1);
        assert_eq!(reloaded.len(), 1);
        let after = &direct[0].1;
        assert_eq!(after.side_one.pokemon[P1].hp, 200);
        assert_eq!(after.side_two.pokemon[[P0, P1][quashed]].hp, 0);
        assert_eq!(saved_quash(after), []);
        assert_eq!(direct[0].0, reloaded[0].0);
        assert_eq!(after.serialize(), reloaded[0].1.serialize());
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn quash_survives_a_second_pause_caused_by_the_entrant() {
    use PokemonIndex::P2;

    let mut paused = pause_with_quash_pending(1);
    paused.side_two.side_conditions.stealth_rock = 1;
    let entrant = &mut paused.side_two.pokemon[P2];
    entrant.hp = 102;
    entrant.ability = Abilities::EMERGENCYEXIT;
    entrant.base_ability = Abilities::EMERGENCYEXIT;
    let again = simulate(&paused, [PASS; 2], [switch(P2), PASS]);
    assert_eq!(again.len(), 1);
    let again = &again[0].1;
    assert!(again.side_two.force_switch);
    assert_eq!(saved_quash(again), [(B, 1)]);
    let finished = simulate(again, [PASS; 2], [switch(P0), PASS]);
    assert_eq!(finished.len(), 1);
    let after = &finished[0].1;
    assert_eq!(after.side_one.pokemon[P1].hp, 200);
    assert_eq!(after.side_two.pokemon[P1].hp, 0);
    assert_eq!(saved_quash(after), []);
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn quash_marker_leaves_with_its_occupant() {
    use PokemonIndex::P2;

    let mut state = battle();
    moves(
        &mut state,
        [Choices::QUASH, Choices::AERIALACE],
        [Choices::NONE, Choices::AERIALACE],
    );
    state.side_two.pokemon[P1].item = Items::EJECTBUTTON;
    state.side_two.pokemon[P2] = state.side_two.pokemon[P0].clone();
    for (_, paused) in simulate(
        &state,
        [action(Foe(1)), action(Foe(1))],
        [PASS, action(Foe(1))],
    ) {
        assert!(paused.side_two.slot_b.as_ref().unwrap().force_switch);
        assert_eq!(saved_quash(&paused), [(B, 1)]);
        for (_, after) in simulate(&paused, [PASS; 2], [PASS, switch(P2)]) {
            assert_eq!(after.side_one.pokemon[P1].hp, 200);
            assert_eq!(saved_quash(&after), []);
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn validation_rejects_quash_markers_without_one_pending_quash() {
    let paused = pause_with_quash_pending(1);
    let encoded = paused.serialize();
    State::try_deserialize(&encoded.replace("SAVEDQUASH:", "")).unwrap();

    let corruptions: [fn(&mut State); 6] = [
        |state| state.side_two.force_switch = false,
        |state| state.side_one.doubles_effects.residual_switch = true,
        |state| state.side_two.pokemon[P1].hp = 0,
        |state| {
            state
                .side_two
                .slot_b
                .as_mut()
                .unwrap()
                .switch_out_move_second_saved_move = Choices::NONE
        },
        |state| {
            let slot = state.side_one.slot_b.as_mut().unwrap();
            assert_eq!(slot.switch_out_move_second_saved_move, Choices::AERIALACE);
            slot.volatile_statuses
                .insert(PokemonVolatileStatus::SAVEDQUASH);
        },
        |state| {
            state.side_one.slot_b = None;
            state.side_two.slot_b = None;
            state.side_one.switch_out_move_second_saved_move = Choices::AERIALACE;
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::SAVEDQUASH);
        },
    ];
    for corrupt in corruptions {
        let mut state = paused.clone();
        corrupt(&mut state);
        for error in [
            state.validate().unwrap_err(),
            State::try_deserialize(&state.serialize()).unwrap_err(),
        ] {
            assert!(error.contains("Quash marker"), "{}", error);
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn quash_marker_reloads_when_only_one_side_has_two_slots() {
    use PokemonIndex::P2;

    let marked = |state: &State| {
        state
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SAVEDQUASH)
    };
    let mut state = battle();
    moves(
        &mut state,
        [Choices::QUASH, Choices::UTURN],
        [Choices::AERIALACE, Choices::NONE],
    );
    state.side_one.pokemon[P2] = state.side_one.pokemon[P1].clone();
    state.side_two.slot_b = None;
    let paused = simulate(
        &state,
        [action(Foe(0)), action(Foe(0))],
        [action(Foe(0)), PASS],
    );
    assert_eq!(paused.len(), 1);
    let paused = &paused[0].1;
    assert!(marked(paused));
    let encoded = paused.serialize();
    let loaded = State::try_deserialize(&encoded).unwrap();
    assert_eq!(loaded.serialize(), encoded);
    let direct = simulate(paused, [PASS, switch(P2)], [PASS; 2]);
    assert_eq!(direct.len(), 1);
    assert!(direct[0].1.side_one.pokemon[P0].hp < 200);
    let reloaded = simulate(&loaded, [PASS, switch(P2)], [PASS; 2]);
    for (_, after) in direct.iter().chain(&reloaded) {
        assert!(!marked(after));
        State::try_deserialize(&after.serialize()).unwrap();
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn instruct_repeats_the_last_target_and_spends_pp_without_using_the_queued_action() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::INSTRUCT],
        [Choices::NONE; 2],
    );
    for pp in [1, 12] {
        state.side_one.pokemon[P0].moves[&M0].pp = pp;
        for (_, after) in simulate(&state, [action(Foe(1)), action(Own(0))], [PASS; 2]) {
            assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, (pp - 2).max(0));
            assert_eq!(after.side_two.pokemon[P0].hp, 200);
            assert!(after.side_two.pokemon[P1].hp < 200);
        }
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn instruct_reuses_the_saved_position_after_serialization_between_turns() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::INSTRUCT, Choices::AERIALACE],
        [Choices::NONE; 2],
    );
    let mut branches = simulate(&state, [PASS, action(Foe(1))], [PASS, PASS]);
    assert_eq!(branches.len(), 1);
    let previous = branches.pop().unwrap().1;
    let encoded = previous.serialize();
    let previous = State::try_deserialize(&encoded).unwrap();
    assert_eq!(previous.serialize(), encoded);
    for (_, after) in simulate(&previous, [action(Own(1)), PASS], [PASS, PASS]) {
        assert_eq!(after.side_two.pokemon[P0].hp, 200);
        assert!(after.side_two.pokemon[P1].hp < previous.side_two.pokemon[P1].hp);
        assert_eq!(after.side_one.pokemon[P1].moves[&M0].pp, 10);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn quick_draw_branches_at_thirty_percent_and_preempts_custap_on_activation() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::AERIALACE, Choices::NONE],
    );
    state.side_one.pokemon[P0].ability = Abilities::QUICKDRAW;
    state.side_one.pokemon[P0].speed = 60;
    state.side_one.pokemon[P0].hp = 1;
    for custap in [Items::NONE, Items::CUSTAPBERRY] {
        state.side_one.pokemon[P0].item = custap;
        let branches = simulate(&state, [action(Foe(0)), PASS], [action(Foe(0)), PASS]);
        let attacked = branches
            .iter()
            .filter(|(_, s)| s.side_two.pokemon[P0].hp < 200)
            .map(|(ins, _)| ins.percentage)
            .sum::<f32>();
        let expected = if custap == Items::NONE { 30.0 } else { 100.0 };
        assert!((attacked - expected).abs() < 0.01);
        if custap == Items::CUSTAPBERRY {
            for (ins, after) in branches {
                assert_eq!(
                    after.side_one.pokemon[P0].item == custap,
                    (ins.percentage - 30.0).abs() < 0.01
                );
            }
        }
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn custap_uses_fractional_priority_and_respects_unnerve_in_the_other_slot() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::QUICKATTACK, Choices::NONE],
        [Choices::QUICKATTACK, Choices::NONE],
    );
    state.side_one.pokemon[P0].item = Items::CUSTAPBERRY;
    state.side_one.pokemon[P0].speed = 60;
    state.side_one.pokemon[P0].hp = 50;
    for (unnerve, consumed) in [(Abilities::NONE, true), (Abilities::UNNERVE, false)] {
        state.side_two.pokemon[P1].ability = unnerve;
        for (ins, after) in simulate(&state, [action(Foe(0)), PASS], [action(Foe(0)), PASS]) {
            assert_eq!(after.side_one.pokemon[P0].item == Items::NONE, consumed);
            let first_hit = ins.instruction_list.iter().find_map(|instruction| {
                if let Instruction::Damage(hit) = instruction {
                    Some(hit.side_ref)
                } else {
                    None
                }
            });
            assert_eq!(first_hit, Some(if consumed { B } else { A }));
        }
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn custap_consumption_transfers_an_item_from_the_partner_via_symbiosis() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::NONE; 2],
    );
    state.side_one.pokemon[P0].hp = 50;
    state.side_one.pokemon[P0].item = Items::CUSTAPBERRY;
    state.side_one.pokemon[P1].ability = Abilities::SYMBIOSIS;
    state.side_one.pokemon[P1].item = Items::LEFTOVERS;
    for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, PASS]) {
        assert_eq!(after.side_one.pokemon[P0].item, Items::LEFTOVERS);
        assert_eq!(after.side_one.pokemon[P1].item, Items::NONE);
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn psychic_terrain_blocks_only_positive_priority_against_grounded_foes() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::QUICKATTACK, Choices::NONE],
        [Choices::NONE; 2],
    );
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 4;
    state.side_two.pokemon[P1].types.0 = PokemonType::FLYING;
    for (target, hit) in [(Foe(0), false), (Foe(1), true), (Own(1), true)] {
        for (_, after) in simulate(&state, [action(target), PASS], [PASS; 2]) {
            let hp = match target {
                Foe(0) => after.side_two.pokemon[P0].hp,
                Foe(1) => after.side_two.pokemon[P1].hp,
                _ => after.side_one.pokemon[P1].hp,
            };
            assert_eq!(hp < 200, hit);
        }
    }
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::NONE; 2],
    );
    state.side_one.pokemon[P0].item = Items::CUSTAPBERRY;
    state.side_one.pokemon[P0].hp = 50;
    for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS; 2]) {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_one.pokemon[P0].item, Items::NONE);
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn commander_removes_tatsugiri_from_actions_and_champions_spread_scaling() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SURF, Choices::NONE],
        [Choices::ORDERUP, Choices::AERIALACE],
    );
    state.side_two.pokemon[P0].id = PokemonName::DONDOZO;
    state.side_two.pokemon[P1].id = PokemonName::TATSUGIRIDROOPY;
    state.side_two.pokemon[P2].hp = 1;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::COMMANDED);
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::COMMANDING);
    let (a, b) = get_all_side_options(&state);
    assert!(a.iter().all(|side| side[0].target != Foe(1)));
    assert!(b
        .iter()
        .all(|side| side[1] == PASS && !matches!(side[0].choice, MoveChoice::Switch(_))));
    moves(
        &mut state,
        [Choices::DAZZLINGGLEAM, Choices::NONE],
        [Choices::ORDERUP, Choices::AERIALACE],
    );
    let mut blank = state.clone();
    blank.side_two.pokemon[P1].hp = 0;
    blank.side_two.pokemon[P2].hp = 0;
    let plain = simulate(&blank, [SELF, PASS], [action(Foe(0)), PASS])[0]
        .1
        .side_two
        .pokemon[P0]
        .hp;
    for (_, after) in simulate(&state, [SELF, PASS], [action(Foe(0)), action(Foe(1))]) {
        assert_eq!(after.side_two.pokemon[P1].hp, 200);
        assert_eq!(after.side_two.pokemon[P1].moves[&M0].pp, 12);
        assert_eq!(after.side_two.defense_boost, 1);
        assert_eq!(
            after.side_two.pokemon[P0].hp == plain,
            cfg!(feature = "champions")
        );
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn dancer_repeats_successful_dance_before_the_next_action_without_pp() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::DRAGONDANCE, Choices::SWORDSDANCE],
        [Choices::NONE; 2],
    );
    state.side_one.pokemon[P1].ability = Abilities::DANCER;
    for (_, after) in simulate(&state, [SELF, SELF], [PASS; 2]) {
        assert_eq!(after.side_one.attack_boost, 1);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().attack_boost, 3);
        assert_eq!(after.side_one.slot_b.as_ref().unwrap().speed_boost, 1);
        assert_eq!(after.side_one.pokemon[P1].moves[&M0].pp, 11);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn telepathy_uses_real_foe_gas_and_pressure_counts_redirected_recipients() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SURF, Choices::NONE],
        [Choices::NONE; 2],
    );
    state.side_one.pokemon[P1].ability = Abilities::TELEPATHY;
    for gas in [Abilities::NONE, Abilities::NEUTRALIZINGGAS] {
        state.side_two.pokemon[P1].ability = gas;
        for (_, after) in simulate(&state, [SELF, PASS], [PASS; 2]) {
            assert_eq!(
                after.side_one.pokemon[P1].hp < 200,
                gas == Abilities::NEUTRALIZINGGAS
            );
            assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, 11);
        }
    }
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::NONE, Choices::FOLLOWME],
    );
    state.side_two.pokemon[P1].ability = Abilities::PRESSURE;
    for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, SELF]) {
        assert_eq!(after.side_one.pokemon[P0].moves[&M0].pp, 10);
    }
}

#[test]
fn spread_bypasses_position_redirection_and_finishes_canonical() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SURF, Choices::NONE],
        [Choices::NONE, Choices::FOLLOWME],
    );
    for (ins, after) in simulate(&state, [SELF, PASS], [PASS, SELF]) {
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert!(after.side_two.pokemon[P1].hp < 200);
        for side in [A, B] {
            assert_eq!(
                ins.instruction_list
                    .iter()
                    .filter(|i| **i == Instruction::SwapSlots(side))
                    .count()
                    % 2,
                0
            );
        }
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn typed_redirection_uses_the_modified_type_before_picking_a_recipient() {
    let mut state = battle();
    state.side_two.pokemon[P1].ability = Abilities::STORMDRAIN;
    for (attack, ability, redirects) in [
        (Choices::ROUND, Abilities::LIQUIDVOICE, true),
        (Choices::WATERGUN, Abilities::NORMALIZE, false),
    ] {
        moves(&mut state, [attack, Choices::NONE], [Choices::NONE; 2]);
        state.side_one.pokemon[P0].ability = ability;
        for (_, after) in simulate(&state, [action(Foe(0)), PASS], [PASS, PASS]) {
            assert_eq!(after.side_two.pokemon[P0].hp == 200, redirects);
            assert_eq!(after.side_two.pokemon[P1].hp, 200);
            assert_eq!(
                after.side_two.slot_b.as_ref().unwrap().special_attack_boost,
                i8::from(redirects)
            );
        }
    }
}

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn wide_guard_applies_to_protectable_status_spread_starting_in_gen7() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::TEETERDANCE, Choices::NONE],
        [Choices::WIDEGUARD, Choices::NONE],
    );
    for (_, after) in simulate(&state, [SELF, PASS], [SELF, PASS]) {
        assert_eq!(
            after
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION),
            cfg!(feature = "gen6"),
        );
        assert_eq!(
            after
                .side_two
                .slot_b
                .unwrap()
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION),
            cfg!(feature = "gen6"),
        );
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn feint_clears_an_ally_shield_in_gen5_and_its_side_guard_from_gen6() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::FEINT, Choices::PROTECT],
        [Choices::SURF, Choices::NONE],
    );
    state.side_one.side_conditions.wide_guard = 1;
    for (branch, after) in simulate(&state, [action(Own(1)), SELF], [SELF, PASS]) {
        assert_eq!(after.side_one.pokemon[P0].hp < 200, !cfg!(feature = "gen5"));
        assert!(after.side_one.pokemon[P1].hp < 200);
        assert!(branch.instruction_list.iter().any(|i| matches!(
            i, Instruction::RemoveVolatileStatus(remove) if remove.volatile_status == PokemonVolatileStatus::PROTECT
        )));
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn quick_guard_does_not_block_quick_draw_or_custap_on_a_zero_priority_move() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::AERIALACE, Choices::NONE],
        [Choices::QUICKGUARD, Choices::NONE],
    );
    state.side_one.pokemon[P0].ability = Abilities::QUICKDRAW;
    state.side_one.pokemon[P0].item = Items::CUSTAPBERRY;
    state.side_one.pokemon[P0].hp = 50;
    for (_, after) in simulate(&state, [action(Foe(1)), PASS], [SELF, PASS]) {
        assert!(after.side_two.pokemon[P1].hp < 200);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn snipe_shot_tracks_its_original_occupant_through_ally_switch() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SNIPESHOT, Choices::NONE],
        [Choices::ALLYSWITCH, Choices::FOLLOWME],
    );
    for (_, after) in simulate(&state, [action(Foe(0)), PASS], [SELF, SELF]) {
        assert_eq!(after.side_two.active_index, P1);
        assert!(after.side_two.pokemon[P0].hp < 200);
        assert_eq!(after.side_two.pokemon[P1].hp, 200);
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn dancer_does_not_copy_a_dance_with_no_effect() {
    let mut state = battle();
    moves(
        &mut state,
        [Choices::SWORDSDANCE, Choices::NONE],
        [Choices::NONE; 2],
    );
    state.side_one.attack_boost = 6;
    state.side_one.pokemon[P1].ability = Abilities::DANCER;
    for (_, after) in simulate(&state, [SELF, PASS], [PASS; 2]) {
        assert_eq!(after.side_one.slot_b.unwrap().attack_boost, 0);
    }
}

#[test]
fn first_action_moves_fail_after_an_aborted_first_attempt() {
    for user in [A, B] {
        for slot in 0..2 {
            for previous in [LastUsedMove::None, LastUsedMove::Switch(P0)] {
                for retried in [
                    Choices::MATBLOCK,
                    Choices::FAKEOUT,
                    Choices::FIRSTIMPRESSION,
                ] {
                    if cfg!(feature = "gen4") && retried == Choices::FIRSTIMPRESSION {
                        continue;
                    }
                    let mut state = battle();
                    state.use_last_used_move = true;
                    let foe = user.get_other_side();
                    let actor = [P0, P1][slot];
                    let own = state.get_side(&user);
                    own.pokemon[actor].replace_move(M0, retried);
                    own.pokemon[actor].speed = 200;
                    if slot == 0 {
                        own.last_used_move = previous;
                    } else {
                        own.slot_b.as_mut().unwrap().last_used_move = previous;
                    }
                    let target = if retried == Choices::MATBLOCK {
                        SELF
                    } else {
                        action(Foe(0))
                    };
                    let foes = state.get_side(&foe);
                    foes.pokemon[P0].replace_move(M0, Choices::FAKEOUT);
                    foes.pokemon[P0].speed = 300;
                    let mut own_action = [PASS; 2];
                    own_action[slot] = target;
                    let run = |state: &State, foe_action: SideAction| match user {
                        A => simulate(state, own_action, foe_action),
                        B => simulate(state, foe_action, own_action),
                    };
                    let foe_action = [action(Foe(slot)), PASS];
                    for (_, after) in run(&state, foe_action) {
                        let mut after = State::try_deserialize(&after.serialize()).unwrap();
                        after.get_side(&foe).pokemon[P0].replace_move(M0, Choices::AERIALACE);
                        after.get_side(&foe).pokemon[P0].speed = 1;
                        let hp = after.get_side(&foe).pokemon[P0].hp;
                        let own_hp = after.get_side(&user).pokemon[actor].hp;
                        for (_, mut next) in run(&after, foe_action) {
                            assert_eq!(next.get_side(&foe).pokemon[P0].hp, hp);
                            assert!(next.get_side(&user).pokemon[actor].hp < own_hp);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn an_aborted_move_that_cannot_repeat_stays_available() {
    for previous in [LastUsedMove::None, LastUsedMove::Switch(P0)] {
        for aborted in [Choices::GIGATONHAMMER, Choices::BLOODMOON] {
            for first_action in [Choices::FAKEOUT, Choices::FIRSTIMPRESSION] {
                let mut state = battle();
                state.use_last_used_move = true;
                moves(
                    &mut state,
                    [aborted, Choices::NONE],
                    [Choices::FAKEOUT, Choices::NONE],
                );
                state.side_one.last_used_move = previous;
                state.side_one.pokemon[P0].replace_move(PokemonMoveIndex::M1, first_action);
                state.side_two.pokemon[P0].speed = 300;
                for (_, after) in simulate(&state, [action(Foe(0)), PASS], [action(Foe(0)), PASS]) {
                    let after = State::try_deserialize(&after.serialize()).unwrap();
                    let options = get_all_side_options(&after).0;
                    assert!(options
                        .iter()
                        .any(|[slot, _]| slot.choice == MoveChoice::Move(M0)));
                    let hp = after.side_two.pokemon[P0].hp;
                    let retry = SlotChoice {
                        choice: MoveChoice::Move(PokemonMoveIndex::M1),
                        target: Foe(0),
                    };
                    for (_, next) in simulate(&after, [retry, PASS], [PASS; 2]) {
                        assert_eq!(next.side_two.pokemon[P0].hp, hp);
                    }
                }
            }
        }
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn tidy_up_clears_substitutes_in_all_four_positions() {
    use poke_engine::engine::state::PokemonVolatileStatus;
    use poke_engine::instruction::Instruction;

    let mut state = battle();
    moves(
        &mut state,
        [Choices::TIDYUP, Choices::NONE],
        [Choices::NONE; 2],
    );
    for side in [&mut state.side_one, &mut state.side_two] {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        side.substitute_health = 11;
        side.swap_slots();
        side.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        side.substitute_health = 50;
        side.swap_slots();
    }
    let branches = simulate(&state, [SELF, PASS], [PASS; 2]);
    assert!(!branches.is_empty());
    for (ins, mut after) in branches {
        let removals = ins
            .instruction_list
            .iter()
            .filter(|instruction| {
                matches!(
                    instruction,
                    Instruction::RemoveVolatileStatus(remove)
                        if remove.volatile_status == PokemonVolatileStatus::SUBSTITUTE
                )
            })
            .count();
        assert_eq!(removals, 4);
        assert_eq!(after.side_one.attack_boost, 1);
        assert_eq!(after.side_one.speed_boost, 1);
        for side in [&mut after.side_one, &mut after.side_two] {
            for _ in 0..2 {
                assert_eq!(side.substitute_health, 0);
                assert!(!side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE));
                side.swap_slots();
            }
        }
    }

    for only_side_one in [true, false] {
        let mut second_slot_only = battle();
        moves(
            &mut second_slot_only,
            [Choices::TIDYUP, Choices::NONE],
            [Choices::NONE; 2],
        );
        let side = if only_side_one {
            &mut second_slot_only.side_one
        } else {
            &mut second_slot_only.side_two
        };
        side.swap_slots();
        side.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        side.substitute_health = 37;
        side.swap_slots();

        let branches = simulate(&second_slot_only, [SELF, PASS], [PASS; 2]);
        assert!(!branches.is_empty());
        for (ins, mut after) in branches {
            let removals = ins
                .instruction_list
                .iter()
                .filter(|instruction| {
                    matches!(
                        instruction,
                        Instruction::RemoveVolatileStatus(remove)
                            if remove.volatile_status == PokemonVolatileStatus::SUBSTITUTE
                    )
                })
                .count();
            assert_eq!(removals, 1);
            assert_eq!(after.side_one.attack_boost, 1);
            assert_eq!(after.side_one.speed_boost, 1);
            let side = if only_side_one {
                &mut after.side_one
            } else {
                &mut after.side_two
            };
            side.swap_slots();
            assert_eq!(side.substitute_health, 0);
            assert!(!side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE));
        }
    }

    let mut slot_one_user = battle();
    moves(
        &mut slot_one_user,
        [Choices::NONE, Choices::TIDYUP],
        [Choices::NONE; 2],
    );
    for side in [&mut slot_one_user.side_one, &mut slot_one_user.side_two] {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        side.substitute_health = 44;
        side.swap_slots();
        side.volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        side.substitute_health = 20;
        side.swap_slots();
    }
    let branches = simulate(&slot_one_user, [PASS, SELF], [PASS; 2]);
    assert!(!branches.is_empty());
    for (ins, mut after) in branches {
        let removals = ins
            .instruction_list
            .iter()
            .filter(|instruction| {
                matches!(
                    instruction,
                    Instruction::RemoveVolatileStatus(remove)
                        if remove.volatile_status == PokemonVolatileStatus::SUBSTITUTE
                )
            })
            .count();
        assert_eq!(removals, 4);
        after.side_one.swap_slots();
        assert_eq!(after.side_one.attack_boost, 1);
        assert_eq!(after.side_one.speed_boost, 1);
        after.side_one.swap_slots();
        for side in [&mut after.side_one, &mut after.side_two] {
            for _ in 0..2 {
                assert_eq!(side.substitute_health, 0);
                assert!(!side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE));
                side.swap_slots();
            }
        }
    }
}

#[test]
fn protect_counts_a_recharging_ally_as_pending() {
    let protections: &[Choices] = if cfg!(feature = "gen4") {
        &[Choices::PROTECT, Choices::ENDURE]
    } else {
        &[Choices::PROTECT, Choices::ENDURE, Choices::WIDEGUARD]
    };

    for &protection in protections {
        for recharging in [false, true] {
            let mut state = battle();
            for index in [PokemonIndex::P2, PokemonIndex::P3] {
                let mon = &mut state.side_two.pokemon[index];
                mon.level = 50;
                mon.hp = 200;
                mon.maxhp = 200;
                mon.speed = 100;
            }
            moves(&mut state, [protection, Choices::NONE], [Choices::NONE; 2]);
            if recharging {
                state.side_one.swap_slots();
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::MUSTRECHARGE);
                state.side_one.swap_slots();
            }
            let foe_switches = [
                SlotChoice {
                    choice: MoveChoice::Switch(PokemonIndex::P2),
                    target: SlotTarget::None,
                },
                SlotChoice {
                    choice: MoveChoice::Switch(PokemonIndex::P3),
                    target: SlotTarget::None,
                },
            ];
            let branches = simulate(&state, [SELF, PASS], foe_switches);
            assert!(!branches.is_empty());
            for (_, after) in branches {
                assert_eq!(after.side_one.side_conditions.protect, i8::from(recharging));
            }
        }
    }

    for recharging in [false, true] {
        let mut state = battle();
        moves(
            &mut state,
            [Choices::PROTECT, Choices::NONE],
            [Choices::NONE; 2],
        );
        if recharging {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::MUSTRECHARGE);
        }
        let branches = simulate(&state, [SELF, PASS], [PASS; 2]);
        assert!(!branches.is_empty());
        for (_, after) in branches {
            assert_eq!(after.side_one.side_conditions.protect, i8::from(recharging));
        }
    }
}

#[test]
fn legacy_cotton_spore_and_poison_gas_select_one_foe() {
    use poke_engine::decision::side_action_from_string;
    use poke_engine::state::PokemonStatus;

    for (attack, name, single) in [
        (
            Choices::COTTONSPORE,
            "cottonspore",
            cfg!(any(feature = "gen4", feature = "gen5")),
        ),
        (Choices::POISONGAS, "poisongas", cfg!(feature = "gen4")),
    ] {
        let mut state = battle();
        moves(&mut state, [attack, Choices::NONE], [Choices::NONE; 2]);
        let targeted = format!("{},0;none", name);
        let untargeted = format!("{};none", name);
        let selected_targeted = side_action_from_string(&targeted, &state.side_one);
        let selected_untargeted = side_action_from_string(&untargeted, &state.side_one);
        assert_eq!(selected_targeted.is_ok(), single);
        assert_eq!(selected_untargeted.is_ok(), !single);
        if let Ok(selected) = selected_targeted {
            let branches = simulate(&state, selected, [PASS; 2]);
            assert!(branches.iter().any(|(_, after)| {
                if attack == Choices::COTTONSPORE {
                    after.side_two.speed_boost == -2
                } else {
                    after.side_two.pokemon[P0].status == PokemonStatus::POISON
                }
            }));
            for (_, after) in branches {
                assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, 0);
                assert_eq!(after.side_two.pokemon[P1].status, PokemonStatus::NONE);
            }
        } else if let Ok(selected) = selected_untargeted {
            let branches = simulate(&state, selected, [PASS; 2]);
            assert!(branches.iter().any(|(_, after)| {
                if attack == Choices::COTTONSPORE {
                    after.side_two.speed_boost == -2
                        && after.side_two.slot_b.as_ref().unwrap().speed_boost == -2
                } else {
                    after.side_two.pokemon[P0].status == PokemonStatus::POISON
                        && after.side_two.pokemon[P1].status == PokemonStatus::POISON
                }
            }));
        }
    }
}
