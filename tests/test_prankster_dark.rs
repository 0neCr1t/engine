#![cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::instruction::{
    BoostInstruction, ChangeStatusInstruction, Instruction, StateInstructions,
};
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex,
    PokemonMoveIndex::{M0, M1},
    PokemonStatus, PokemonType, SideReference, State,
};

fn singles(user_move: Choices, foe_type: PokemonType) -> State {
    let mut state = State::default();
    let user = state.side_one.get_active();
    user.ability = Abilities::PRANKSTER;
    user.hp = user.maxhp / 2;
    user.replace_move(M0, user_move);
    let foe = state.side_two.get_active();
    foe.types.0 = foe_type;
    foe.replace_move(M0, Choices::SPLASH);
    state
}

fn effects(branches: &[StateInstructions]) -> Vec<(f32, Vec<Instruction>)> {
    branches
        .iter()
        .map(|branch| {
            let list = branch
                .instruction_list
                .iter()
                .filter(|instruction| !matches!(instruction, Instruction::DecrementPP(_)))
                .cloned()
                .collect();
            (branch.percentage, list)
        })
        .collect()
}

fn play(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(M0);
    let branches = generate_instructions_from_move_pair(state, &action, &action, false);
    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn nothing() -> Vec<(f32, Vec<Instruction>)> {
    vec![(100.0, vec![])]
}

#[test]
fn dark_foe_does_not_stop_moves_without_a_foe_target() {
    for user_move in [
        Choices::REFLECT,
        Choices::LIGHTSCREEN,
        Choices::TAILWIND,
        Choices::SAFEGUARD,
        Choices::NASTYPLOT,
        Choices::SWORDSDANCE,
        Choices::RECOVER,
        Choices::PROTECT,
        Choices::STEALTHROCK,
        Choices::SPIKES,
        Choices::CALMMIND,
        Choices::DESTINYBOND,
        Choices::MAGNETRISE,
        Choices::FOCUSENERGY,
        Choices::BATONPASS,
        Choices::RAINDANCE,
        Choices::TRICKROOM,
        Choices::CURSE,
    ] {
        let dark = effects(&play(&mut singles(user_move, PokemonType::DARK)));
        let normal = effects(&play(&mut singles(user_move, PokemonType::NORMAL)));
        assert_eq!(dark, normal, "{user_move:?}");
        assert_ne!(dark, nothing(), "{user_move:?}");
    }
}

#[test]
fn dark_foe_stops_moves_aimed_at_it() {
    for user_move in [
        Choices::THUNDERWAVE,
        Choices::TAUNT,
        Choices::PARTINGSHOT,
        Choices::DEFOG,
    ] {
        let prepare = |foe_type| {
            let mut state = singles(user_move, foe_type);
            state.side_one.side_conditions.stealth_rock = 1;
            state
        };

        assert_eq!(
            effects(&play(&mut prepare(PokemonType::DARK))),
            nothing(),
            "{user_move:?}"
        );
        assert_ne!(
            effects(&play(&mut prepare(PokemonType::NORMAL))),
            nothing(),
            "{user_move:?}"
        );
    }
}

#[test]
fn magic_bounce_and_absorbing_abilities_act_before_the_dark_immunity() {
    let mut state = singles(Choices::THUNDERWAVE, PokemonType::DARK);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    let paralysis = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::NONE,
        new_status: PokemonStatus::PARALYZE,
    });
    assert!(effects(&play(&mut state))
        .iter()
        .any(|(_, list)| list == &[paralysis.clone()]));

    let mut state = singles(Choices::LEECHSEED, PokemonType::DARK);
    state.side_two.get_active().ability = Abilities::SAPSIPPER;
    let boost = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::Attack,
        amount: 1,
    });
    assert_eq!(effects(&play(&mut state)), vec![(100.0, vec![boost])]);
}

#[test]
fn dark_foe_stops_an_attack_called_by_sleep_talk() {
    let damages = |foe_type| {
        let mut state = singles(Choices::SLEEPTALK, foe_type);
        let user = state.side_one.get_active();
        user.status = PokemonStatus::SLEEP;
        user.replace_move(M1, Choices::TACKLE);
        play(&mut state).iter().any(|branch| {
            branch
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::Damage(_)))
        })
    };

    assert!(!damages(PokemonType::DARK));
    assert!(damages(PokemonType::NORMAL));
}

#[test]
fn foe_that_turned_dark_with_protean_this_turn_is_immune() {
    let dragged = |ability| {
        let mut state = singles(Choices::ROAR, PokemonType::NORMAL);
        let user = state.side_one.get_active();
        user.hp = user.maxhp;
        let foe = state.side_two.get_active();
        foe.ability = ability;
        foe.replace_move(M0, Choices::NIGHTSLASH);
        play(&mut state).iter().any(|branch| {
            branch
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::Switch(_)))
        })
    };

    assert!(!dragged(Abilities::PROTEAN));
    assert!(dragged(Abilities::NONE));
}

#[cfg(feature = "terastallization")]
#[test]
fn foe_that_terastallized_into_dark_this_turn_is_immune() {
    for (foe_action, paralyzed) in [
        (MoveChoice::MoveTera(M0), false),
        (MoveChoice::Move(M0), true),
    ] {
        let mut state = singles(Choices::THUNDERWAVE, PokemonType::NORMAL);
        state.side_two.get_active().tera_type = PokemonType::DARK;

        let branches = generate_instructions_from_move_pair(
            &mut state,
            &MoveChoice::Move(M0),
            &foe_action,
            false,
        );

        let changes_status = branches.iter().any(|branch| {
            branch
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::ChangeStatus(_)))
        });
        assert_eq!(changes_status, paralyzed);
    }
}

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    use poke_engine::decision::generate_instructions_from_side_actions;
    use poke_engine::engine::state::{SlotChoice, SlotTarget};
    use poke_engine::instruction::{ChangeSideConditionInstruction, DecrementPPInstruction};
    use poke_engine::state::{pokemon_index_iter, ActiveSlot, PokemonSideCondition};
    use PokemonIndex::{P0, P1};
    use SideReference::{SideOne, SideTwo};

    fn battle(user_move: Choices, dark: (SideReference, PokemonIndex)) -> State {
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b = Some(ActiveSlot {
                active_index: P1,
                ..ActiveSlot::default()
            });
            for index in pokemon_index_iter() {
                side.pokemon[index].hp = 0;
            }
            for index in [P0, P1] {
                let pokemon = &mut side.pokemon[index];
                pokemon.level = 50;
                pokemon.maxhp = 200;
                pokemon.hp = 150;
                pokemon.speed = 100;
                pokemon.ability = Abilities::NONE;
                pokemon.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
                pokemon.base_types = pokemon.types;
            }
        }
        let user = &mut state.side_one.pokemon[P0];
        user.ability = Abilities::PRANKSTER;
        user.replace_move(M0, user_move);
        user.moves[&M0].pp = 12;
        state.get_side(&dark.0).pokemon[dark.1].types.1 = PokemonType::DARK;
        state
    }

    fn turn(state: &mut State, target: SlotTarget) -> Vec<StateInstructions> {
        state.validate().unwrap();
        let before = format!("{state:?}");
        let user = SlotChoice {
            choice: MoveChoice::Move(M0),
            target,
        };
        let branches = generate_instructions_from_side_actions(
            state,
            &[user, SlotChoice::NONE],
            &[SlotChoice::NONE; 2],
            false,
        );
        for branch in &branches {
            state.apply_instructions(&branch.instruction_list);
            state.reverse_instructions(&branch.instruction_list);
        }
        assert_eq!(format!("{state:?}"), before);
        branches
    }

    fn spent_pp() -> Instruction {
        Instruction::DecrementPP(DecrementPPInstruction {
            side_ref: SideOne,
            move_index: M0,
            amount: 1,
        })
    }

    #[test]
    fn dark_foe_in_any_slot_does_not_stop_moves_without_a_foe_target() {
        for dark in [(SideTwo, P0), (SideTwo, P1)] {
            for user_move in [
                Choices::REFLECT,
                Choices::SAFEGUARD,
                Choices::NASTYPLOT,
                Choices::RECOVER,
                Choices::STEALTHROCK,
                Choices::FOLLOWME,
                Choices::CALMMIND,
                Choices::DESTINYBOND,
                Choices::IMPRISON,
            ] {
                let changed = turn(&mut battle(user_move, dark), SlotTarget::None);
                let normal = turn(&mut battle(user_move, (SideOne, P0)), SlotTarget::None);
                assert_eq!(changed, normal, "{user_move:?}");
                assert_ne!(changed[0].instruction_list, [spent_pp()], "{user_move:?}");
            }
        }

        let branches = turn(
            &mut battle(Choices::REFLECT, (SideTwo, P0)),
            SlotTarget::None,
        );
        let reflect = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: SideOne,
            side_condition: PokemonSideCondition::Reflect,
            amount: 5,
        });
        assert!(branches[0].instruction_list.contains(&reflect));
    }

    #[test]
    fn dark_ally_receives_moves_and_dark_foe_does_not() {
        for user_move in [Choices::HELPINGHAND, Choices::SWAGGER, Choices::DECORATE] {
            let dark = turn(&mut battle(user_move, (SideOne, P1)), SlotTarget::Own(1));
            let normal = turn(&mut battle(user_move, (SideTwo, P0)), SlotTarget::Own(1));
            assert_eq!(dark, normal, "{user_move:?}");
            assert!(
                dark.iter().any(|b| b.instruction_list != [spent_pp()]),
                "{:?}",
                user_move
            );
        }
        for user_move in [
            Choices::THUNDERWAVE,
            Choices::TAUNT,
            Choices::PARTINGSHOT,
            Choices::DEFOG,
            Choices::SWAGGER,
        ] {
            let mut state = battle(user_move, (SideTwo, P1));
            state.side_one.side_conditions.stealth_rock = 1;
            let blocked = turn(&mut state, SlotTarget::Foe(1));
            assert_eq!(blocked.len(), 1, "{user_move:?}");
            assert_eq!(blocked[0].instruction_list, [spent_pp()], "{user_move:?}");
        }
    }

    #[test]
    fn spread_move_only_skips_the_dark_foe() {
        for (dark, attack_boosts) in [(P0, [0, -1]), (P1, [-1, 0])] {
            let mut state = battle(Choices::GROWL, (SideTwo, dark));
            let branches = turn(&mut state, SlotTarget::None);
            assert_eq!(branches.len(), 1);
            state.apply_instructions(&branches[0].instruction_list);
            let boosts = [
                state.side_two.attack_boost,
                state.side_two.slot_b.as_ref().unwrap().attack_boost,
            ];
            assert_eq!(boosts, attack_boosts);
        }
    }

    #[test]
    fn quash_does_not_delay_a_dark_foe() {
        for (dark, blocked) in [(P0, true), (P1, false)] {
            let mut state = battle(Choices::QUASH, (SideTwo, dark));
            for index in [P0, P1] {
                let foe = &mut state.side_two.pokemon[index];
                foe.replace_move(M0, Choices::TAUNT);
                foe.moves[&M0].pp = 12;
            }
            state.side_two.pokemon[P0].speed = 200;
            state.side_two.pokemon[P1].speed = 90;
            let attack = |target| SlotChoice {
                choice: MoveChoice::Move(M0),
                target: SlotTarget::Foe(target),
            };
            let branches = generate_instructions_from_side_actions(
                &mut state,
                &[attack(0), SlotChoice::NONE],
                &[attack(0), attack(1)],
                false,
            );
            let first_pp = branches[0]
                .instruction_list
                .iter()
                .position(|i| matches!(i, Instruction::DecrementPP(d) if d.side_ref == SideTwo))
                .unwrap();
            let slot_one_focused = branches[0].instruction_list[..first_pp]
                .iter()
                .filter(|i| matches!(i, Instruction::SwapSlots(SideTwo)))
                .count()
                % 2
                == 1;
            assert_eq!(slot_one_focused, !blocked);
        }
    }
}
