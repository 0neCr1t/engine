use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{ApplyVolatileStatusInstruction, Instruction, StateInstructions};
#[cfg(any(feature = "gen1", feature = "gen9"))]
use poke_engine::instruction::{DamageInstruction, RemoveVolatileStatusInstruction};
use poke_engine::state::{PokemonMoveIndex, SideReference, State};

#[cfg(not(any(feature = "gen1", feature = "gen2")))]
use poke_engine::engine::{abilities::Abilities, items::Items};
#[cfg(feature = "gen9")]
use poke_engine::instruction::{HealInstruction, SetSecondMoveSwitchOutMoveInstruction};
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::state::{PokemonStatus, PokemonType};

fn tied_state(side_one_move: Choices, side_two_move: Choices) -> State {
    let mut state = State::default();
    for (side, choice) in [
        (&mut state.side_one, side_one_move),
        (&mut state.side_two, side_two_move),
    ] {
        let active = side.get_active();
        active.hp = 400;
        active.maxhp = 400;
        active.speed = 100;
        active.replace_move(PokemonMoveIndex::M0, choice);
    }
    state
}

fn run_turn(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_instructions_from_move_pair(state, &action, &action, false);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn half_of_each_fixed_order(state: &State) -> Vec<StateInstructions> {
    let mut side_one_faster = state.clone();
    side_one_faster.side_one.get_active().speed += 1;
    let mut side_two_faster = state.clone();
    side_two_faster.side_two.get_active().speed += 1;

    let mut branches = run_turn(&mut side_one_faster);
    branches.extend(run_turn(&mut side_two_faster));
    for branch in &mut branches {
        branch.percentage *= 0.5;
    }
    branches
}

fn final_sides(state: &mut State) -> Vec<(String, String, String)> {
    let mut outcomes = Vec::new();
    for branch in run_turn(state) {
        state.apply_instructions(&branch.instruction_list);
        outcomes.push((
            format!("{:.3}", branch.percentage),
            format!("{:?}", state.side_one),
            format!("{:?}", state.side_two),
        ));
        state.reverse_instructions(&branch.instruction_list);
    }
    outcomes.sort();
    outcomes
}

fn tied_states() -> Vec<State> {
    let states = vec![
        tied_state(Choices::TACKLE, Choices::BITE),
        tied_state(Choices::BITE, Choices::TACKLE),
        tied_state(Choices::BITE, Choices::BITE),
    ];

    #[cfg(not(feature = "gen1"))]
    let mut states = states;

    #[cfg(not(feature = "gen1"))]
    states.push(tied_state(Choices::PROTECT, Choices::PROTECT));

    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    {
        let mut choice_band = tied_state(Choices::TACKLE, Choices::SPLASH);
        choice_band.side_one.get_active().item = Items::CHOICEBAND;
        states.push(choice_band);

        let mut huge_power = tied_state(Choices::TACKLE, Choices::SPLASH);
        huge_power.side_one.get_active().ability = Abilities::HUGEPOWER;
        states.push(huge_power);
    }

    #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
    {
        let mut hex = tied_state(Choices::HEX, Choices::SPLASH);
        hex.side_two.get_active().types.0 = PokemonType::WATER;
        hex.side_two.get_active().status = PokemonStatus::BURN;
        states.push(hex);
        states.push(life_orb_state());
        states.push(tied_state(Choices::TACKLE, Choices::IRONHEAD));
        states.push(tied_state(Choices::TACKLE, Choices::UTURN));
        states.push(tied_state(Choices::UTURN, Choices::UTURN));
    }

    states
}

#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
fn life_orb_state() -> State {
    let mut state = tied_state(Choices::TACKLE, Choices::SPLASH);
    state.side_one.get_active().hp = 300;
    state.side_one.get_active().item = Items::LIFEORB;
    state
}

#[test]
fn speed_tie_is_half_of_each_fixed_order() {
    for mut state in tied_states() {
        let expected = half_of_each_fixed_order(&state);

        let branches = run_turn(&mut state);

        assert_eq!(branches, expected, "{state:?}");
    }
}

#[test]
fn speed_tie_is_symmetric_between_sides() {
    for mut state in tied_states() {
        let mut swapped = state.clone();
        std::mem::swap(&mut swapped.side_one, &mut swapped.side_two);
        let mut expected: Vec<_> = final_sides(&mut swapped)
            .into_iter()
            .map(|(percentage, side_one, side_two)| (percentage, side_two, side_one))
            .collect();
        expected.sort();

        assert_eq!(final_sides(&mut state), expected);
    }
}

#[cfg(any(feature = "gen1", feature = "gen9"))]
fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

#[cfg(any(feature = "gen1", feature = "gen9"))]
fn assert_side_two_flinches(
    side_two_move: Choices,
    side_one_damage: i16,
    side_two_damage: i16,
    flinch_percentage: f32,
) {
    let mut state = tied_state(Choices::POUND, side_two_move);

    let branches = run_turn(&mut state);

    let hit_side_one = damage(SideReference::SideOne, side_one_damage);
    let hit_side_two = damage(SideReference::SideTwo, side_two_damage);
    let expected = [
        (50.0, vec![hit_side_two.clone(), hit_side_one.clone()]),
        (
            50.0 - flinch_percentage,
            vec![hit_side_one.clone(), hit_side_two],
        ),
        (
            flinch_percentage,
            vec![
                hit_side_one,
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::FLINCH,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::FLINCH,
                }),
            ],
        ),
    ];
    assert_eq!(branches.len(), expected.len());
    for (branch, (percentage, instruction_list)) in branches.iter().zip(expected) {
        assert!((branch.percentage - percentage).abs() < 0.001);
        assert_eq!(branch.instruction_list, instruction_list);
    }
}

#[test]
#[cfg(feature = "gen1")]
fn side_two_bite_flinches_in_a_speed_tie() {
    assert_side_two_flinches(Choices::BITE, 72, 48, 5.0);
}

#[test]
#[cfg(feature = "gen9")]
fn side_two_flinching_moves_flinch_in_a_speed_tie() {
    assert_side_two_flinches(Choices::BITE, 48, 48, 15.0);
    assert_side_two_flinches(Choices::IRONHEAD, 63, 48, 15.0);
}

#[test]
#[cfg(not(feature = "gen1"))]
fn each_side_protects_when_it_moves_first_in_a_speed_tie() {
    let mut state = tied_state(Choices::PROTECT, Choices::PROTECT);

    let branches = run_turn(&mut state);

    assert_eq!(branches.len(), 2);
    for (branch, side_ref) in branches
        .iter()
        .zip([SideReference::SideOne, SideReference::SideTwo])
    {
        assert_eq!(branch.percentage, 50.0);
        assert_eq!(
            branch.instruction_list[0],
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::PROTECT,
            })
        );
    }
}

#[test]
#[cfg(feature = "gen9")]
fn life_orb_applies_once_per_order_in_a_speed_tie() {
    let branches = run_turn(&mut life_orb_state());

    let order = StateInstructions {
        percentage: 50.0,
        instruction_list: vec![
            damage(SideReference::SideTwo, 61),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: -40,
            }),
        ],
    };
    assert_eq!(branches, vec![order.clone(), order]);
}

#[test]
#[cfg(feature = "gen9")]
fn side_two_uturn_keeps_the_foe_move_pending_in_a_speed_tie() {
    let mut state = tied_state(Choices::TACKLE, Choices::UTURN);

    let branches = run_turn(&mut state);

    let saved_move = |new_choice| {
        Instruction::SetSideOneMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction {
            new_choice,
            previous_choice: Choices::NONE,
        })
    };
    let expected = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                damage(SideReference::SideTwo, 48),
                damage(SideReference::SideOne, 55),
                Instruction::ToggleSideTwoForceSwitch,
                saved_move(Choices::NONE),
            ],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                damage(SideReference::SideOne, 55),
                Instruction::ToggleSideTwoForceSwitch,
                saved_move(Choices::TACKLE),
            ],
        },
    ];
    assert_eq!(branches, expected);
}
