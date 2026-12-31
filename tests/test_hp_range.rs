#![cfg(not(feature = "gen1"))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{DamageInstruction, Instruction, StateInstructions};
use poke_engine::state::{PokemonMoveIndex, SideReference, State};

#[cfg(not(feature = "gen2"))]
use poke_engine::engine::abilities::Abilities;
#[cfg(not(feature = "gen2"))]
use poke_engine::instruction::HealInstruction;

#[cfg(not(feature = "gen2"))]
use poke_engine::engine::items::Items;
#[cfg(not(any(feature = "gen2", feature = "gen3", feature = "gen4")))]
use poke_engine::engine::state::Terrain;
#[cfg(not(any(feature = "gen2", feature = "gen3")))]
use poke_engine::engine::state::Weather;
#[cfg(not(any(feature = "gen2", feature = "gen3")))]
use poke_engine::instruction::{
    ChangeItemInstruction, ChangeStatusInstruction, DecrementWishInstruction,
};
#[cfg(not(any(feature = "gen2", feature = "gen3", feature = "gen4")))]
use poke_engine::instruction::{
    ChangeTerrain, ChangeVolatileStatusDurationInstruction, RemoveVolatileStatusInstruction,
};
#[cfg(not(any(feature = "gen2", feature = "gen3")))]
use poke_engine::state::{PokemonIndex, PokemonStatus, PokemonType};

fn state_with_hp(side_one: (i16, i16), side_two: (i16, i16)) -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    for (side, (hp, maxhp)) in [
        (&mut state.side_one, side_one),
        (&mut state.side_two, side_two),
    ] {
        let active = side.get_active();
        active.hp = hp;
        active.maxhp = maxhp;
    }
    state
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

#[cfg(not(feature = "gen2"))]
fn heal(side_ref: SideReference, heal_amount: i16) -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref,
        heal_amount,
    })
}

fn play_turn(
    state: &mut State,
    side_one_move: Choices,
    side_two_move: Choices,
) -> Vec<StateInstructions> {
    let index = PokemonMoveIndex::M0;
    state
        .side_one
        .get_active()
        .replace_move(index, side_one_move);
    state
        .side_two
        .get_active()
        .replace_move(index, side_two_move);

    let before = format!("{:?}", state);
    let choice = MoveChoice::Move(index);
    let branches = generate_instructions_from_move_pair(state, &choice, &choice, false);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        for side in [&state.side_one, &state.side_two] {
            let active = side.get_active_immutable();
            assert!(
                (0..=active.maxhp).contains(&active.hp),
                "{}/{} after {:?}",
                active.hp,
                active.maxhp,
                branch
            );
        }
        #[cfg(feature = "doubles")]
        assert_eq!(Ok(()), state.validate());
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{:?}", state));
    }
    branches
}

fn assert_single_branch(branches: Vec<StateInstructions>, instruction_list: Vec<Instruction>) {
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list,
        }],
        branches
    );
}

#[test]
fn pain_split_caps_the_user_at_its_maximum_hp() {
    let mut state = state_with_hp((181, 281), (581, 600));

    let branches = play_turn(&mut state, Choices::PAINSPLIT, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideOne, -100),
            damage(SideReference::SideTwo, 200),
        ],
    );
}

#[test]
fn pain_split_caps_the_target_at_its_maximum_hp() {
    let mut state = state_with_hp((581, 600), (181, 281));

    let branches = play_turn(&mut state, Choices::PAINSPLIT, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideOne, 200),
            damage(SideReference::SideTwo, -100),
        ],
    );
}

#[test]
fn draining_move_does_not_revive_a_user_fainted_by_destiny_bond() {
    let mut state = state_with_hp((46, 100), (5, 100));
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DESTINYBOND);

    let branches = play_turn(&mut state, Choices::GIGADRAIN, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideTwo, 5),
            damage(SideReference::SideOne, 46),
            #[cfg(any(feature = "gen2", feature = "gen3"))]
            Instruction::ToggleEndOfTurnPending,
        ],
    );
}

#[cfg(not(feature = "gen2"))]
#[test]
fn liquid_ooze_takes_only_the_remaining_hp() {
    let mut state = state_with_hp((5, 100), (20, 100));
    state.side_two.get_active().ability = Abilities::LIQUIDOOZE;

    let branches = play_turn(&mut state, Choices::GIGADRAIN, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideTwo, 20),
            heal(SideReference::SideOne, -5),
            #[cfg(feature = "gen3")]
            Instruction::ToggleEndOfTurnPending,
        ],
    );
}

#[cfg(not(feature = "gen2"))]
#[test]
fn foe_does_not_heal_a_user_fainted_by_liquid_ooze() {
    let mut state = state_with_hp((5, 100), (100, 100));
    state.side_two.get_active().ability = Abilities::LIQUIDOOZE;

    let branches = play_turn(&mut state, Choices::GIGADRAIN, Choices::TACKLE);

    for branch in branches {
        let side_one_instructions: Vec<_> = branch
            .instruction_list
            .into_iter()
            .filter(|instruction| {
                matches!(
                    instruction,
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        ..
                    }) | Instruction::Heal(HealInstruction {
                        side_ref: SideReference::SideOne,
                        ..
                    })
                )
            })
            .collect();
        assert_eq!(
            vec![heal(SideReference::SideOne, -5)],
            side_one_instructions
        );
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn shell_bell_does_not_revive_the_user_of_explosion() {
    let mut state = state_with_hp((60, 100), (40, 100));
    state.side_one.get_active().item = Items::SHELLBELL;

    let branches = play_turn(&mut state, Choices::EXPLOSION, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideOne, 60),
            damage(SideReference::SideTwo, 40),
        ],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn solar_power_takes_an_eighth_of_the_maximum_hp_until_the_user_faints() {
    for (hp, lost) in [(317, 39), (316, 39), (39, 39), (28, 28), (1, 1)] {
        for weather in [Weather::SUN, Weather::HARSHSUN] {
            let mut state = state_with_hp((hp, 317), (100, 100));
            state.side_one.get_active().ability = Abilities::SOLARPOWER;
            state.weather.weather_type = weather;
            state.weather.turns_remaining = -1;

            let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

            assert_single_branch(branches, vec![damage(SideReference::SideOne, lost)]);
        }
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
fn both_sides() -> [SideReference; 2] {
    [SideReference::SideOne, SideReference::SideTwo]
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
fn state_with_black_sludge(side_ref: SideReference, hp: i16) -> State {
    let mut state = state_with_hp((400, 400), (400, 400));
    let holder = state.get_side(&side_ref).get_active();
    holder.item = Items::BLACKSLUDGE;
    holder.hp = hp;
    state
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn black_sludge_takes_an_eighth_of_the_maximum_hp_until_the_holder_faints() {
    for side_ref in both_sides() {
        for (hp, lost) in [(400, 50), (200, 50), (50, 50), (10, 10), (1, 1)] {
            let mut state = state_with_black_sludge(side_ref, hp);

            let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

            assert_single_branch(branches, vec![damage(side_ref, lost)]);
        }
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn black_sludge_does_not_damage_a_holder_with_magic_guard() {
    for side_ref in both_sides() {
        for hp in [400, 200, 10] {
            let mut state = state_with_black_sludge(side_ref, hp);
            state.get_side(&side_ref).get_active().ability = Abilities::MAGICGUARD;

            let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

            assert_single_branch(branches, vec![]);
        }
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn black_sludge_heals_a_poison_type_by_a_sixteenth_of_the_maximum_hp() {
    for side_ref in both_sides() {
        for ability in [Abilities::NONE, Abilities::MAGICGUARD] {
            for (hp, instructions) in [
                (200, vec![heal(side_ref, 25)]),
                (390, vec![heal(side_ref, 10)]),
                (400, vec![]),
            ] {
                let mut state = state_with_black_sludge(side_ref, hp);
                let holder = state.get_side(&side_ref).get_active();
                holder.types.1 = PokemonType::POISON;
                holder.ability = ability;

                let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

                assert_single_branch(branches, instructions);
            }
        }
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn poison_heal_does_not_revive_a_holder_fainted_by_black_sludge() {
    for side_ref in both_sides() {
        let mut state = state_with_black_sludge(side_ref, 10);
        let holder = state.get_side(&side_ref).get_active();
        holder.ability = Abilities::POISONHEAL;
        holder.status = PokemonStatus::POISON;

        let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

        assert_single_branch(branches, vec![damage(side_ref, 10)]);
    }
}

#[cfg(not(feature = "gen2"))]
#[test]
fn draining_move_keeps_a_user_alive_after_contact_damage() {
    let moves: &[Choices] = if cfg!(feature = "gen3") {
        &[Choices::LEECHLIFE]
    } else {
        &[Choices::LEECHLIFE, Choices::DRAINPUNCH]
    };
    for &draining_move in moves {
        let mut state = state_with_hp((10, 300), (60, 300));
        state.side_one.get_active().attack = 500;
        state.side_one.get_active().special_attack = 500;
        state.side_two.get_active().ability = Abilities::ROUGHSKIN;

        let branches = play_turn(&mut state, draining_move, Choices::SPLASH);

        assert_single_branch(
            branches,
            vec![
                damage(SideReference::SideTwo, 60),
                damage(SideReference::SideOne, 10),
                heal(SideReference::SideOne, 30),
                #[cfg(feature = "gen3")]
                Instruction::ToggleEndOfTurnPending,
            ],
        );
    }
}

#[cfg(not(feature = "gen2"))]
#[test]
fn shell_bell_holder_still_heals_with_a_draining_move_after_contact_damage() {
    let mut state = state_with_hp((10, 300), (60, 300));
    let user = state.side_one.get_active();
    user.attack = 500;
    user.special_attack = 500;
    user.item = Items::SHELLBELL;
    state.side_two.get_active().ability = Abilities::ROUGHSKIN;

    let branches = play_turn(&mut state, Choices::LEECHLIFE, Choices::SPLASH);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideTwo, 60),
            damage(SideReference::SideOne, 10),
            heal(SideReference::SideOne, 7),
            #[cfg(feature = "gen3")]
            Instruction::ToggleEndOfTurnPending,
        ],
    );
}

#[cfg(not(feature = "gen2"))]
#[test]
fn draining_move_does_not_panic_with_an_invalid_maximum_hp() {
    let mut state = state_with_hp((10, -1), (20, 100));
    let index = PokemonMoveIndex::M0;
    state
        .side_one
        .get_active()
        .replace_move(index, Choices::GIGADRAIN);
    state
        .side_two
        .get_active()
        .replace_move(index, Choices::SPLASH);
    let choice = MoveChoice::Move(index);

    let branches = generate_instructions_from_move_pair(&mut state, &choice, &choice, false);

    assert_single_branch(
        branches,
        vec![
            damage(SideReference::SideTwo, 20),
            heal(SideReference::SideOne, -10),
            #[cfg(feature = "gen3")]
            Instruction::ToggleEndOfTurnPending,
        ],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn draining_move_keeps_a_user_alive_after_innards_out() {
    for draining_move in [Choices::GIGADRAIN, Choices::DRAINPUNCH] {
        let mut state = state_with_hp((40, 300), (50, 300));
        state.side_one.get_active().attack = 500;
        state.side_one.get_active().special_attack = 500;
        state.side_two.get_active().ability = Abilities::INNARDSOUT;

        let branches = play_turn(&mut state, draining_move, Choices::SPLASH);

        assert_single_branch(
            branches,
            vec![
                damage(SideReference::SideTwo, 50),
                damage(SideReference::SideOne, 40),
                heal(SideReference::SideOne, 25),
            ],
        );
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn weather_ability_heals_before_black_sludge() {
    for (ability, weather, hp, healed) in [
        (Abilities::DRYSKIN, Weather::RAIN, 10, 50),
        (Abilities::RAINDISH, Weather::RAIN, 30, 25),
        (Abilities::ICEBODY, Weather::HAIL, 30, 25),
    ] {
        for side_ref in both_sides() {
            let mut state = state_with_black_sludge(side_ref, hp);
            state.get_side(&side_ref).get_active().ability = ability;
            state
                .get_side(&side_ref.get_other_side())
                .get_active()
                .types
                .1 = PokemonType::ICE;
            state.weather.weather_type = weather;
            state.weather.turns_remaining = -1;

            let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

            assert_single_branch(branches, vec![heal(side_ref, healed), damage(side_ref, 50)]);
        }
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn sitrus_berry_is_eaten_before_a_weather_ability_heals() {
    for (ability, weather, healed) in [
        (Abilities::DRYSKIN, Weather::RAIN, 50),
        (Abilities::RAINDISH, Weather::RAIN, 25),
        (Abilities::ICEBODY, Weather::HAIL, 25),
    ] {
        let mut state = state_with_hp((190, 400), (100, 100));
        let holder = state.side_one.get_active();
        holder.ability = ability;
        holder.item = Items::SITRUSBERRY;
        state.side_two.get_active().types.1 = PokemonType::ICE;
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;

        let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

        assert_eq!(branches.len(), 1);
        let instructions = &branches[0].instruction_list;
        assert_eq!(
            instructions
                .iter()
                .filter(|instruction| matches!(instruction, Instruction::Heal(_)))
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                heal(SideReference::SideOne, 100),
                heal(SideReference::SideOne, healed),
            ]
        );
        assert!(
            instructions.contains(&Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::SITRUSBERRY,
                new_item: Items::NONE,
            }))
        );
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn solar_power_acts_before_leftovers() {
    for (hp, instructions) in [
        (
            317,
            vec![
                damage(SideReference::SideOne, 39),
                heal(SideReference::SideOne, 19),
            ],
        ),
        (28, vec![damage(SideReference::SideOne, 28)]),
    ] {
        let mut state = state_with_hp((hp, 317), (100, 100));
        let holder = state.side_one.get_active();
        holder.ability = Abilities::SOLARPOWER;
        holder.item = Items::LEFTOVERS;
        state.weather.weather_type = Weather::SUN;
        state.weather.turns_remaining = -1;

        let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

        assert_single_branch(branches, instructions);
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_leftovers_precedes_burn() {
    let burn = if cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6")) {
        50
    } else {
        25
    };
    for (hp, expected) in [
        (400, vec![damage(SideReference::SideOne, burn)]),
        (
            20,
            vec![
                heal(SideReference::SideOne, 25),
                damage(SideReference::SideOne, burn.min(45)),
            ],
        ),
        (
            30,
            vec![
                heal(SideReference::SideOne, 25),
                damage(SideReference::SideOne, burn),
            ],
        ),
    ] {
        let mut state = state_with_hp((hp, 400), (400, 400));
        let holder = state.side_one.get_active();
        holder.item = Items::LEFTOVERS;
        holder.status = PokemonStatus::BURN;

        assert_single_branch(
            play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
            expected,
        );
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_hydration_cures_before_poison() {
    let mut state = state_with_hp((20, 400), (400, 400));
    let holder = state.side_one.get_active();
    holder.ability = Abilities::HYDRATION;
    holder.status = PokemonStatus::POISON;
    state.weather.weather_type = Weather::RAIN;
    state.weather.turns_remaining = -1;

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideOne,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::POISON,
            new_status: PokemonStatus::NONE,
        })],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_poison_heal_waits_until_after_orb_turn() {
    let mut state = state_with_hp((200, 400), (400, 400));
    let holder = state.side_one.get_active();
    holder.ability = Abilities::POISONHEAL;
    holder.item = Items::TOXICORB;

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideOne,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::TOXIC,
        })],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_wish_and_sand_depend_on_generation() {
    let mut state = state_with_hp((10, 400), (400, 400));
    state.side_one.wish = (1, 200);
    state.side_two.get_active().types.1 = PokemonType::GROUND;
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;
    let decrement = Instruction::DecrementWish(DecrementWishInstruction {
        side_ref: SideReference::SideOne,
    });
    let expected = if cfg!(feature = "gen4") {
        vec![
            heal(SideReference::SideOne, 200),
            decrement,
            damage(SideReference::SideOne, 25),
        ]
    } else {
        vec![damage(SideReference::SideOne, 10), decrement]
    };

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        expected,
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_leech_seed_uses_speed_after_priority_actions() {
    let mut state = state_with_hp((400, 400), (400, 400));
    state.side_one.get_active().types.1 = PokemonType::GHOST;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
    }

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::QUICKATTACK),
        vec![
            damage(SideReference::SideOne, 50),
            damage(SideReference::SideTwo, 50),
            heal(SideReference::SideOne, 50),
        ],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_sitrus_berry_follows_weather_from_gen7() {
    let mut state = state_with_hp((201, 400), (400, 400));
    let holder = state.side_one.get_active();
    holder.item = Items::SITRUSBERRY;
    holder.status = PokemonStatus::POISON;
    state.side_two.get_active().types.1 = PokemonType::GROUND;
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;
    let sand = damage(SideReference::SideOne, 25);
    let poison = damage(SideReference::SideOne, 50);
    let eat = Instruction::ChangeItem(ChangeItemInstruction {
        side_ref: SideReference::SideOne,
        current_item: Items::SITRUSBERRY,
        new_item: Items::NONE,
    });
    let restore = heal(SideReference::SideOne, 100);
    let expected = if cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6")) {
        vec![sand, poison, restore, eat]
    } else {
        vec![sand, restore, eat, poison]
    };

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        expected,
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn residual_order_trick_room_starts_with_the_slower_side() {
    for (trick_room, sides) in [
        (false, [SideReference::SideOne, SideReference::SideTwo]),
        (true, [SideReference::SideTwo, SideReference::SideOne]),
    ] {
        let mut state = state_with_hp((400, 400), (400, 400));
        state.side_two.get_active().speed = 50;
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = if trick_room { 3 } else { 0 };
        for side in [&mut state.side_one, &mut state.side_two] {
            side.get_active().status = PokemonStatus::POISON;
        }

        let branches = play_turn(&mut state, Choices::SPLASH, Choices::SPLASH);

        assert_eq!(branches.len(), 1);
        assert_eq!(
            branches[0].instruction_list[..2],
            sides.map(|side_ref| damage(side_ref, 50))
        );
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3", feature = "gen4")))]
#[test]
fn residual_order_sand_creates_room_for_grassy_terrain_healing() {
    let mut state = state_with_hp((400, 400), (400, 400));
    state.side_two.get_active().types.1 = PokemonType::GROUND;
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 2;

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        vec![
            damage(SideReference::SideOne, 25),
            heal(SideReference::SideOne, 25),
            Instruction::DecrementTerrainTurnsRemaining,
        ],
    );
}

#[cfg(not(any(feature = "gen2", feature = "gen3", feature = "gen4")))]
#[test]
fn residual_order_trapping_precedes_yawn_and_perish_before_terrain_ends() {
    let mut state = state_with_hp((400, 400), (400, 400));
    for volatile in [
        PokemonVolatileStatus::PARTIALLYTRAPPED,
        PokemonVolatileStatus::YAWN,
        PokemonVolatileStatus::PERISH1,
    ] {
        state.side_one.volatile_statuses.insert(volatile);
    }
    state.side_one.volatile_status_durations.yawn = 1;
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 1;
    let trap_damage = if cfg!(feature = "gen5") { 25 } else { 50 };

    assert_single_branch(
        play_turn(&mut state, Choices::SPLASH, Choices::SPLASH),
        vec![
            damage(SideReference::SideOne, trap_damage),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::YAWN,
            }),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::YAWN,
                amount: -1,
            }),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            }),
            damage(SideReference::SideOne, 400 - trap_damage),
            Instruction::DecrementTerrainTurnsRemaining,
            Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::NONE,
                new_terrain_turns_remaining: 0,
                previous_terrain: Terrain::PSYCHICTERRAIN,
                previous_terrain_turns_remaining: 0,
            }),
        ],
    );
}
