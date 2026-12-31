#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::SideAction;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::doubles::turn::generate_instructions_from_side_actions;
use poke_engine::engine::generate_instructions::{
    generate_instructions_from_move_pair, BURN_RESIDUAL_DAMAGE_PCT,
};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Weather,
};
#[cfg(not(feature = "gen4"))]
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, RemoveVolatileStatusInstruction, SetSavedMoveTargetInstruction,
    SetSecondMoveSwitchOutMoveInstruction, SwitchInstruction,
};
use poke_engine::instruction::{
    BoostInstruction, ChangeDamageDealtDamageInstruction, ChangeStatusInstruction,
    DamageInstruction, DecrementPPInstruction, HealInstruction, Instruction, StateInstructions,
};
use poke_engine::state::{
    ActiveSlot, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, Side,
    SideReference, State,
};

const S1: SideReference = SideReference::SideOne;
const S2: SideReference = SideReference::SideTwo;

fn doubles_state(speeds: [i16; 4]) -> State {
    let mut state = State::default();
    for (side, speeds) in [
        (&mut state.side_one, [speeds[0], speeds[1]]),
        (&mut state.side_two, [speeds[2], speeds[3]]),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        });
        for (index, speed, boost_move) in [
            (PokemonIndex::P0, speeds[0], Choices::SWORDSDANCE),
            (PokemonIndex::P1, speeds[1], Choices::IRONDEFENSE),
        ] {
            let pokemon = &mut side.pokemon[index];
            pokemon.speed = speed;
            pokemon.replace_move(PokemonMoveIndex::M0, boost_move);
            pokemon.replace_move(PokemonMoveIndex::M1, Choices::TACKLE);
        }
    }
    state
}

fn set_move(side: &mut Side, index: PokemonIndex, choice: Choices) {
    side.pokemon[index].replace_move(PokemonMoveIndex::M2, choice);
}

fn slot(choice: MoveChoice, target: SlotTarget) -> SlotChoice {
    SlotChoice { choice, target }
}

fn boost() -> SlotChoice {
    slot(MoveChoice::Move(PokemonMoveIndex::M0), SlotTarget::None)
}

fn tackle(foe: usize) -> SlotChoice {
    slot(MoveChoice::Move(PokemonMoveIndex::M1), SlotTarget::Foe(foe))
}

fn third(target: SlotTarget) -> SlotChoice {
    slot(MoveChoice::Move(PokemonMoveIndex::M2), target)
}

fn swap_count(branch: &StateInstructions, side: SideReference) -> usize {
    branch
        .instruction_list
        .iter()
        .filter(|i| **i == Instruction::SwapSlots(side))
        .count()
}

fn run(state: &mut State, s1: SideAction, s2: SideAction) -> Vec<StateInstructions> {
    let before = format!("{:?}", state);
    let serialized = state.serialize();
    let branches = generate_instructions_from_side_actions(state, &s1, &s2, false);
    assert_eq!(before, format!("{:?}", state));
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total - 100.0).abs() < 1e-3, "branches sum to {}", total);
    for branch in branches.iter() {
        assert_eq!(0, swap_count(branch, S1) % 2, "non-canonical {:?}", branch);
        assert_eq!(0, swap_count(branch, S2) % 2, "non-canonical {:?}", branch);
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(serialized, state.serialize());
        assert_eq!(before, format!("{:?}", state));
    }
    branches
}

fn after(state: &State, branch: &StateInstructions) -> State {
    let mut next = state.clone();
    next.apply_instructions(&branch.instruction_list);
    next
}

fn boost_order(branch: &StateInstructions) -> Vec<(SideReference, usize)> {
    branch
        .instruction_list
        .iter()
        .filter_map(|i| match i {
            Instruction::Boost(b) if b.stat == PokemonBoostableStat::Attack => {
                Some((b.side_ref, 0))
            }
            Instruction::Boost(b) if b.stat == PokemonBoostableStat::Defense => {
                Some((b.side_ref, 1))
            }
            _ => None,
        })
        .collect()
}

fn position_of(branch: &StateInstructions, f: impl Fn(&Instruction) -> bool) -> usize {
    branch.instruction_list.iter().position(f).unwrap()
}

fn slot_b(side: &Side) -> &ActiveSlot {
    side.slot_b.as_ref().unwrap()
}

#[test]
fn test_four_actors_move_by_speed() {
    let mut state = doubles_state([120, 110, 105, 95]);
    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(1, branches.len());
    assert_eq!(
        vec![(S1, 0), (S1, 1), (S2, 0), (S2, 1)],
        boost_order(&branches[0])
    );
}

#[test]
fn test_two_way_speed_tie_branches_evenly() {
    let mut state = doubles_state([100, 120, 100, 80]);
    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(2, branches.len());
    assert_eq!(50.0, branches[0].percentage);
    assert_eq!(
        vec![(S1, 1), (S1, 0), (S2, 0), (S2, 1)],
        boost_order(&branches[0])
    );
    assert_eq!(
        vec![(S1, 1), (S2, 0), (S1, 0), (S2, 1)],
        boost_order(&branches[1])
    );
}

#[test]
fn test_four_way_speed_tie_gives_24_orders() {
    let mut state = doubles_state([100, 100, 100, 100]);
    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(24, branches.len());
    for branch in branches.iter() {
        assert!((branch.percentage - 100.0 / 24.0).abs() < 1e-4);
    }
}

#[test]
fn test_trick_room_reverses_order() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 3;
    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(
        vec![(S2, 1), (S2, 0), (S1, 1), (S1, 0)],
        boost_order(&branches[0])
    );
}

#[test]
fn test_priority_moves_first() {
    let mut state = doubles_state([120, 110, 105, 95]);
    set_move(&mut state.side_two, PokemonIndex::P1, Choices::QUICKATTACK);
    let branches = run(
        &mut state,
        [boost(), boost()],
        [boost(), third(SlotTarget::Foe(0))],
    );
    let branch = &branches[0];
    let damage = position_of(
        branch,
        |i| matches!(i, Instruction::Damage(d) if d.side_ref == S1),
    );
    let first_boost = position_of(branch, |i| matches!(i, Instruction::Boost(_)));
    assert!(damage < first_boost);
}

#[test]
fn test_speed_drop_reorders_from_gen8() {
    let mut state = doubles_state([120, 90, 105, 50]);
    set_move(&mut state.side_one, PokemonIndex::P0, Choices::ICYWIND);
    let branches = run(
        &mut state,
        [third(SlotTarget::Foe(0)), boost()],
        [boost(), boost()],
    );
    let hit = branches
        .iter()
        .max_by(|a, b| a.percentage.partial_cmp(&b.percentage).unwrap())
        .unwrap();
    {
        let order = boost_order(hit);
        if cfg!(any(
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        )) {
            assert_eq!(vec![(S1, 1), (S2, 0), (S2, 1)], order);
        } else {
            assert_eq!(vec![(S2, 0), (S1, 1), (S2, 1)], order);
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn test_mega_speed_applies_to_move_order_after_gen6() {
    use poke_engine::pokemon::PokemonName;
    let mut state = doubles_state([100, 50, 120, 40]);
    let lopunny = &mut state.side_one.pokemon[PokemonIndex::P0];
    lopunny.id = PokemonName::LOPUNNY;
    lopunny.item = Items::LOPUNNITE;
    let branches = run(
        &mut state,
        [
            slot(MoveChoice::MoveMega(PokemonMoveIndex::M0), SlotTarget::None),
            boost(),
        ],
        [boost(), boost()],
    );
    let order = boost_order(&branches[0]);
    if cfg!(feature = "gen6") {
        assert_eq!(vec![(S2, 0), (S1, 0), (S1, 1), (S2, 1)], order);
    } else {
        assert_eq!(vec![(S1, 0), (S2, 0), (S1, 1), (S2, 1)], order);
    }
    assert!(after(&state, &branches[0]).side_one.pokemon[PokemonIndex::P0].mega_evolved);
}

#[test]
fn test_switch_then_move_hits_the_entrant() {
    let mut state = doubles_state([120, 110, 105, 95]);
    let branches = run(
        &mut state,
        [
            slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
            boost(),
        ],
        [tackle(0), boost()],
    );
    let next = after(&state, &branches[0]);
    assert_eq!(PokemonIndex::P2, next.side_one.active_index);
    assert_eq!(100, next.side_one.pokemon[PokemonIndex::P0].hp);
    assert!(next.side_one.pokemon[PokemonIndex::P2].hp < 100);
}

#[test]
fn test_move_hits_the_chosen_foe() {
    let mut state = doubles_state([120, 110, 105, 95]);
    let branches = run(&mut state, [tackle(1), boost()], [boost(), boost()]);
    let next = after(&state, &branches[0]);
    assert_eq!(100, next.side_two.pokemon[PokemonIndex::P0].hp);
    assert!(next.side_two.pokemon[PokemonIndex::P1].hp < 100);
}

#[test]
fn test_fainted_foe_is_retargeted_and_does_not_act() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.side_two.pokemon[PokemonIndex::P1].hp = 1;
    let branches = run(&mut state, [tackle(1), tackle(1)], [boost(), boost()]);
    let branch = &branches[0];
    let next = after(&state, branch);
    assert_eq!(0, next.side_two.pokemon[PokemonIndex::P1].hp);
    assert!(next.side_two.pokemon[PokemonIndex::P0].hp < 100);
    assert_eq!(vec![(S2, 0)], boost_order(branch));
}

#[test]
fn test_protect_covers_only_its_slot() {
    let mut state = doubles_state([120, 110, 105, 95]);
    set_move(&mut state.side_two, PokemonIndex::P0, Choices::PROTECT);
    let branches = run(
        &mut state,
        [tackle(0), tackle(1)],
        [third(SlotTarget::None), boost()],
    );
    let next = after(&state, &branches[0]);
    assert_eq!(100, next.side_two.pokemon[PokemonIndex::P0].hp);
    assert!(next.side_two.pokemon[PokemonIndex::P1].hp < 100);
    assert_eq!(1, next.side_two.side_conditions.protect);
}

#[test]
fn test_pivot_suspends_and_resumes_pending_actions() {
    let mut state = doubles_state([120, 110, 105, 95]);
    set_move(&mut state.side_one, PokemonIndex::P0, Choices::UTURN);
    let branches = run(
        &mut state,
        [third(SlotTarget::Foe(0)), boost()],
        [boost(), tackle(0)],
    );
    assert_eq!(1, branches.len());
    assert!(boost_order(&branches[0]).is_empty());
    let mut pivoted = after(&state, &branches[0]);
    assert!(pivoted.side_one.force_switch);
    assert_eq!(
        Choices::IRONDEFENSE,
        slot_b(&pivoted.side_one).switch_out_move_second_saved_move
    );
    assert_eq!(
        Choices::SWORDSDANCE,
        pivoted.side_two.switch_out_move_second_saved_move
    );
    assert_eq!(
        Choices::TACKLE,
        slot_b(&pivoted.side_two).switch_out_move_second_saved_move
    );
    assert_eq!(
        SlotTarget::Foe(0),
        slot_b(&pivoted.side_two).saved_move_target
    );

    let none = SlotChoice::NONE;
    let resumed = run(
        &mut pivoted,
        [
            slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
            none,
        ],
        [none, none],
    );
    assert_eq!(1, resumed.len());
    assert_eq!(vec![(S1, 1), (S2, 0)], boost_order(&resumed[0]));
    let next = after(&pivoted, &resumed[0]);
    assert!(!next.side_one.force_switch);
    assert_eq!(PokemonIndex::P2, next.side_one.active_index);
    assert!(next.side_one.pokemon[PokemonIndex::P2].hp < 100);
    for side in [&next.side_one, &next.side_two] {
        assert_eq!(Choices::NONE, side.switch_out_move_second_saved_move);
        assert_eq!(
            Choices::NONE,
            slot_b(side).switch_out_move_second_saved_move
        );
        assert_eq!(SlotTarget::None, slot_b(side).saved_move_target);
    }
}

#[cfg(not(feature = "gen4"))]
fn in_slot(index: usize, chosen: SlotChoice, other: SlotChoice) -> SideAction {
    if index == 0 {
        [chosen, other]
    } else {
        [other, chosen]
    }
}

#[cfg(not(feature = "gen4"))]
fn eject_state(speeds: [i16; 4], ejected: usize) -> State {
    let mut state = doubles_state(speeds);
    set_move(&mut state.side_one, PokemonIndex::P1, Choices::UTURN);
    let holder = [PokemonIndex::P0, PokemonIndex::P1][ejected];
    state.side_two.pokemon[holder].item = Items::EJECTBUTTON;
    let reserve = &mut state.side_two.pokemon[PokemonIndex::P2];
    reserve.replace_move(PokemonMoveIndex::M1, Choices::TACKLE);
    reserve.speed = 130;
    state
}

#[cfg(not(feature = "gen4"))]
fn saved_action(side: &Side, slot: usize) -> (Choices, SlotTarget) {
    if slot == 0 {
        (
            side.switch_out_move_second_saved_move,
            side.saved_move_target,
        )
    } else {
        let slot = slot_b(side);
        (
            slot.switch_out_move_second_saved_move,
            slot.saved_move_target,
        )
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn test_ejected_pokemon_drops_its_pending_action_when_replaced() {
    for ejected in [0, 1] {
        let mut speeds = [60, 110, 105, 105];
        speeds[2 + ejected] = 50;
        let mut state = eject_state(speeds, ejected);
        let reserve = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
        let pass = [SlotChoice::NONE; 2];
        let paused = run(
            &mut state,
            [tackle(ejected), SlotChoice::NONE],
            in_slot(ejected, tackle(0), boost()),
        );
        let mut paused = after(&state, &paused[0]);
        assert_eq!(
            (Choices::TACKLE, SlotTarget::Foe(0)),
            saved_action(&paused.side_two, ejected)
        );

        let replaced = run(
            &mut paused,
            pass,
            in_slot(ejected, reserve, SlotChoice::NONE),
        );

        let mut expected = vec![
            Instruction::SetSideTwoMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction {
                previous_choice: Choices::TACKLE,
                new_choice: Choices::NONE,
            }),
            Instruction::SetSavedMoveTarget(SetSavedMoveTargetInstruction {
                side_ref: S2,
                last_used: false,
                new_target: SlotTarget::None.code(),
                previous_target: SlotTarget::Foe(0).code(),
            }),
            Instruction::ToggleSideTwoForceSwitch,
            Instruction::Switch(SwitchInstruction {
                side_ref: S2,
                previous_index: [PokemonIndex::P0, PokemonIndex::P1][ejected],
                next_index: PokemonIndex::P2,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: S2,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: S2,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
        ];
        if ejected == 1 {
            expected.insert(0, Instruction::SwapSlots(S2));
            expected.push(Instruction::SwapSlots(S2));
        }
        assert_eq!(1, replaced.len());
        assert_eq!(expected, replaced[0].instruction_list);

        let mut next_turn = after(&paused, &replaced[0]);
        let pivoted = run(
            &mut next_turn,
            [boost(), third(SlotTarget::Foe(1 - ejected))],
            in_slot(ejected, tackle(0), boost()),
        );
        let mut pivoted = after(&next_turn, &pivoted[0]);
        let resumed = run(&mut pivoted, [SlotChoice::NONE, reserve], pass);
        assert_eq!(vec![(S2, 1 - ejected), (S1, 0)], boost_order(&resumed[0]));
        assert!(!resumed[0]
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::Damage(d) if d.side_ref == S1)));
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn test_pivot_after_an_ejection_resumes_only_the_partner() {
    for ejected in [0, 1] {
        let partner = 1 - ejected;
        let mut state = eject_state([120, 110, 105, 95], ejected);
        let reserve = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
        let pass = [SlotChoice::NONE; 2];
        let paused = run(
            &mut state,
            [tackle(ejected), third(SlotTarget::Foe(partner))],
            in_slot(ejected, tackle(0), boost()),
        );
        let mut paused = after(&state, &paused[0]);

        let replaced = run(
            &mut paused,
            pass,
            in_slot(ejected, reserve, SlotChoice::NONE),
        );

        let mut pivoted = after(&paused, &replaced[0]);
        assert!(slot_b(&pivoted.side_one).force_switch);
        assert_eq!(
            (Choices::NONE, SlotTarget::None),
            saved_action(&pivoted.side_two, ejected)
        );
        assert_eq!(
            (
                [Choices::SWORDSDANCE, Choices::IRONDEFENSE][partner],
                SlotTarget::None
            ),
            saved_action(&pivoted.side_two, partner)
        );

        let resumed = run(&mut pivoted, [SlotChoice::NONE, reserve], pass);
        assert_eq!(vec![(S2, partner)], boost_order(&resumed[0]));
        assert!(!resumed[0]
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::Damage(d) if d.side_ref == S1)));
    }
}

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7"))]
#[test]
fn test_pursuit_hits_a_switching_foe_first() {
    let mut state = doubles_state([120, 110, 105, 95]);
    set_move(&mut state.side_one, PokemonIndex::P1, Choices::PURSUIT);
    let branches = run(
        &mut state,
        [boost(), third(SlotTarget::Foe(1))],
        [
            slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
            boost(),
        ],
    );
    let branch = &branches[0];
    let damage = position_of(
        branch,
        |i| matches!(i, Instruction::Damage(d) if d.side_ref == S2),
    );
    let switch = position_of(
        branch,
        |i| matches!(i, Instruction::Switch(s) if s.side_ref == S2),
    );
    assert!(damage < switch);
    let next = after(&state, branch);
    assert!(next.side_two.pokemon[PokemonIndex::P0].hp < 100);
    assert_eq!(100, next.side_two.pokemon[PokemonIndex::P1].hp);
    assert_eq!(100, next.side_two.pokemon[PokemonIndex::P2].hp);
}

#[test]
fn test_end_of_turn_runs_once_per_slot() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 3;
    state.side_one.side_conditions.reflect = 3;
    set_move(&mut state.side_one, PokemonIndex::P1, Choices::PROTECT);
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;
    state.side_two.pokemon[PokemonIndex::P1].item = Items::LEFTOVERS;
    state.side_two.pokemon[PokemonIndex::P1].hp = 50;
    state
        .side_two
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLINCH);
    let none = SlotChoice::NONE;
    let branches = run(&mut state, [none, third(SlotTarget::None)], [boost(), none]);
    assert_eq!(1, branches.len());
    let next = after(&state, &branches[0]);
    assert_eq!(2, next.side_two.attack_boost);
    assert_eq!(2, next.weather.turns_remaining);
    assert_eq!(2, next.side_one.side_conditions.reflect);
    let burn = (100.0 * BURN_RESIDUAL_DAMAGE_PCT) as i16;
    assert_eq!(100 - burn, next.side_one.pokemon[PokemonIndex::P1].hp);
    assert_eq!(56, next.side_two.pokemon[PokemonIndex::P1].hp);
    assert!(!slot_b(&next.side_one)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTECT));
    assert_eq!(1, slot_b(&next.side_one).protect);
    assert!(!slot_b(&next.side_two)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH));
}

#[test]
fn test_replacement_of_a_fainted_protector_starts_without_a_protect_streak() {
    let mut state = doubles_state([120, 110, 105, 95]);
    set_move(&mut state.side_one, PokemonIndex::P0, Choices::PROTECT);
    set_move(&mut state.side_one, PokemonIndex::P1, Choices::PROTECT);
    set_move(&mut state.side_one, PokemonIndex::P2, Choices::PROTECT);
    state.side_one.pokemon[PokemonIndex::P0].status = PokemonStatus::BURN;
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    let none = SlotChoice::NONE;
    let protect = third(SlotTarget::None);

    let knockout = run(&mut state, [protect, protect], [boost(), boost()]);
    assert_eq!(1, knockout.len());
    let mut knocked_out = after(&state, &knockout[0]);
    assert_eq!(0, knocked_out.side_one.pokemon[PokemonIndex::P0].hp);

    let switch = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
    let replacement = run(&mut knocked_out, [switch, none], [none, none]);
    assert_eq!(1, replacement.len());
    let mut replaced = after(&knocked_out, &replacement[0]);
    assert_eq!(PokemonIndex::P2, replaced.side_one.active_index);
    assert_eq!(0, replaced.side_one.side_conditions.protect);
    assert_eq!(1, slot_b(&replaced.side_one).protect);

    let protected = run(&mut replaced, [protect, none], [boost(), boost()]);
    assert_eq!(1, protected.len());
    assert_eq!(
        1,
        after(&replaced, &protected[0])
            .side_one
            .side_conditions
            .protect
    );
}

#[test]
fn test_double_replacement_clears_the_protect_streak_of_both_slots() {
    let mut state = doubles_state([120, 110, 105, 95]);
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        set_move(&mut state.side_one, index, Choices::PROTECT);
        state.side_one.pokemon[index].status = PokemonStatus::BURN;
        state.side_one.pokemon[index].hp = 1;
    }
    let protect = third(SlotTarget::None);

    let knockout = run(&mut state, [protect, protect], [boost(), boost()]);
    assert_eq!(1, knockout.len());
    let mut knocked_out = after(&state, &knockout[0]);
    assert_eq!(0, knocked_out.side_one.pokemon[PokemonIndex::P0].hp);
    assert_eq!(0, knocked_out.side_one.pokemon[PokemonIndex::P1].hp);

    let first = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
    let second = slot(MoveChoice::Switch(PokemonIndex::P3), SlotTarget::None);
    let replacement = run(&mut knocked_out, [first, second], [SlotChoice::NONE; 2]);
    assert_eq!(1, replacement.len());
    let replaced = after(&knocked_out, &replacement[0]);
    assert_eq!(PokemonIndex::P2, replaced.side_one.active_index);
    assert_eq!(PokemonIndex::P3, slot_b(&replaced.side_one).active_index);
    assert_eq!(0, replaced.side_one.side_conditions.protect);
    assert_eq!(0, slot_b(&replaced.side_one).protect);
}

fn assert_oracle(state: &mut State, s1: MoveChoice, s2: MoveChoice, branch_on_damage: bool) {
    let singles = generate_instructions_from_move_pair(state, &s1, &s2, branch_on_damage);
    let wrap = |c| [slot(c, SlotTarget::None), SlotChoice::NONE];
    let doubles =
        generate_instructions_from_side_actions(state, &wrap(s1), &wrap(s2), branch_on_damage);
    assert_eq!(singles.len(), doubles.len(), "{:?}\n{:?}", singles, doubles);
    for (s, d) in singles.iter().zip(doubles.iter()) {
        assert_eq!(s.instruction_list, d.instruction_list);
        assert!((s.percentage - d.percentage).abs() < 1e-3);
    }
}

fn oracle_state(s1: Choices, s2: Choices, s1_speed: i16) -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = s1_speed;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, s1);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, s2);
    state
}

#[test]
fn test_one_active_oracle_matches_singles() {
    let m0 = MoveChoice::Move(PokemonMoveIndex::M0);
    for (s1, s2, speed, branch_on_damage) in [
        (Choices::TACKLE, Choices::TACKLE, 150, false),
        (Choices::TACKLE, Choices::TACKLE, 100, false),
        (Choices::WATERGUN, Choices::SPLASH, 150, true),
        (Choices::PROTECT, Choices::TACKLE, 50, false),
        (Choices::THUNDERWAVE, Choices::SPLASH, 150, false),
        (Choices::UTURN, Choices::TACKLE, 150, false),
        (Choices::SUCKERPUNCH, Choices::TACKLE, 50, false),
    ] {
        assert_oracle(&mut oracle_state(s1, s2, speed), m0, m0, branch_on_damage);
    }

    let mut state = oracle_state(Choices::TACKLE, Choices::TACKLE, 150);
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_two.get_active().item = Items::LEFTOVERS;
    assert_oracle(&mut state, MoveChoice::Switch(PokemonIndex::P1), m0, false);
    assert_oracle(&mut state, m0, m0, false);
}

fn decrements_pp(branches: &[StateInstructions]) -> bool {
    branches.iter().any(|branch| {
        branch
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::DecrementPP(_)))
    })
}

#[test]
fn test_choice_without_move_ignores_ally_target() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.side_one.pokemon[PokemonIndex::P0].moves[&PokemonMoveIndex::M0].pp = 5;
    let branches = run(
        &mut state,
        [slot(MoveChoice::None, SlotTarget::Own(1)), boost()],
        [boost(), boost()],
    );
    assert_eq!(1, branches.len());
    let branch = &branches[0];
    assert_eq!(100.0, branch.percentage);
    let effects: Vec<_> = branch
        .instruction_list
        .iter()
        .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
        .cloned()
        .collect();
    let mut expected = Vec::new();
    for (side_ref, stat) in [
        (S1, PokemonBoostableStat::Defense),
        (S2, PokemonBoostableStat::Attack),
        (S2, PokemonBoostableStat::Defense),
    ] {
        expected.extend([
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref,
                move_index: PokemonMoveIndex::M0,
                amount: 1,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref,
                stat,
                amount: 2,
            }),
        ]);
    }
    assert_eq!(expected, effects);
    assert_eq!(vec![(S1, 1), (S2, 0), (S2, 1)], boost_order(branch));
    let next = after(&state, branch);
    assert_eq!(100, next.side_one.pokemon[PokemonIndex::P1].hp);
    assert_eq!(
        5,
        next.side_one.pokemon[PokemonIndex::P0].moves[&PokemonMoveIndex::M0].pp
    );
    for (side, index) in [
        (&next.side_one, PokemonIndex::P1),
        (&next.side_two, PokemonIndex::P0),
        (&next.side_two, PokemonIndex::P1),
    ] {
        assert_eq!(31, side.pokemon[index].moves[&PokemonMoveIndex::M0].pp);
    }
}

#[test]
fn test_resumed_recharge_ignores_ally_target() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.side_one.force_switch = true;
    state.side_two.switch_out_move_second_saved_move = Choices::RECHARGE;
    state.side_two.saved_move_target = SlotTarget::Own(1);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    state.side_two.pokemon[PokemonIndex::P0].moves[&PokemonMoveIndex::M0].pp = 5;
    let none = SlotChoice::NONE;
    let branches = run(
        &mut state,
        [
            slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
            none,
        ],
        [none, none],
    );
    assert!(!decrements_pp(&branches));
    for branch in branches.iter() {
        let next = after(&state, branch);
        assert_eq!(100, next.side_two.pokemon[PokemonIndex::P1].hp);
        assert!(!next
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE));
        assert_eq!(SlotTarget::None, next.side_two.saved_move_target);
    }
}

fn team_preview(selection: [PokemonIndex; 4]) -> SideAction {
    [
        slot(MoveChoice::TeamPreviewDoubles(selection), SlotTarget::None),
        SlotChoice::NONE,
    ]
}

#[test]
fn test_invalid_team_preview_changes_nothing() {
    use PokemonIndex::*;
    let valid = team_preview([P2, P3, P0, P1]);
    let mut state = doubles_state([100, 100, 100, 100]);
    state.team_preview = true;
    for (s1, s2) in [
        (team_preview([P2, P2, P0, P1]), valid),
        (valid, team_preview([P0, P1, P2, P0])),
        (valid, [SlotChoice::NONE, SlotChoice::NONE]),
    ] {
        assert_eq!(vec![StateInstructions::default()], run(&mut state, s1, s2));
    }
    let branches = run(&mut state, valid, valid);
    assert!(branches
        .iter()
        .all(|b| b.instruction_list.contains(&Instruction::ToggleTeamPreview)));

    state.team_preview = false;
    assert_eq!(
        vec![StateInstructions::default()],
        run(&mut state, valid, valid)
    );
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn test_slush_rush_acts_first_in_snow_unless_weather_is_suppressed() {
    let mut state = doubles_state([100, 60, 90, 80]);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::SLUSHRUSH;
    state.weather.weather_type = Weather::SNOW;
    state.weather.turns_remaining = 5;

    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(1, branches.len());
    assert_eq!(
        vec![(S1, 1), (S1, 0), (S2, 0), (S2, 1)],
        boost_order(&branches[0])
    );

    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::CLOUDNINE;
    let branches = run(&mut state, [boost(), boost()], [boost(), boost()]);
    assert_eq!(1, branches.len());
    assert_eq!(
        vec![(S1, 0), (S2, 0), (S2, 1), (S1, 1)],
        boost_order(&branches[0])
    );
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn test_blizzard_cannot_miss_either_foe_in_snow() {
    let mut state = doubles_state([120, 110, 100, 90]);
    set_move(&mut state.side_one, PokemonIndex::P0, Choices::BLIZZARD);
    state.weather.weather_type = Weather::SNOW;
    state.weather.turns_remaining = 5;

    let branches = run(
        &mut state,
        [third(SlotTarget::None), SlotChoice::NONE],
        [SlotChoice::NONE; 2],
    );

    let used = Instruction::DecrementPP(DecrementPPInstruction {
        side_ref: S1,
        move_index: PokemonMoveIndex::M2,
        amount: 1,
    });
    let hit = Instruction::Damage(DamageInstruction {
        side_ref: S2,
        damage_amount: 64,
    });
    let swap = Instruction::SwapSlots(S2);
    let [freeze_first, freeze_second] = [PokemonIndex::P0, PokemonIndex::P1].map(|pokemon_index| {
        Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: S2,
            pokemon_index,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::FREEZE,
        })
    });
    let expected = [
        (81.0, vec![&used, &hit, &swap, &hit, &swap]),
        (9.0, vec![&used, &hit, &swap, &hit, &freeze_second, &swap]),
        (9.0, vec![&used, &hit, &swap, &hit, &swap, &freeze_first]),
        (
            1.0,
            vec![
                &used,
                &hit,
                &swap,
                &hit,
                &swap,
                &freeze_first,
                &swap,
                &freeze_second,
                &swap,
            ],
        ),
    ]
    .map(|(percentage, instructions)| StateInstructions {
        percentage,
        instruction_list: instructions
            .into_iter()
            .cloned()
            .chain([Instruction::DecrementWeatherTurnsRemaining])
            .collect(),
    });
    assert_eq!(expected.to_vec(), branches);
}

#[test]
#[cfg(any(feature = "gen9", feature = "champions"))]
fn test_ice_body_heals_the_second_slot_in_snow() {
    let mut state = doubles_state([120, 110, 100, 90]);
    let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
    holder.ability = Abilities::ICEBODY;
    holder.maxhp = 300;
    state.weather.weather_type = Weather::SNOW;
    state.weather.turns_remaining = 5;

    let branches = run(&mut state, [SlotChoice::NONE; 2], [SlotChoice::NONE; 2]);

    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::DecrementWeatherTurnsRemaining,
                Instruction::SwapSlots(S1),
                Instruction::Heal(HealInstruction {
                    side_ref: S1,
                    heal_amount: 18,
                }),
                Instruction::SwapSlots(S1),
            ],
        }],
        branches
    );
}

#[test]
fn test_focus_punch_and_avalanche_ignore_damage_from_the_previous_turn() {
    let switch = slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None);
    for choice in [Choices::FOCUSPUNCH, Choices::AVALANCHE] {
        for foe_action in [switch, third(SlotTarget::None)] {
            let mut state = doubles_state([120, 110, 105, 95]);
            state.use_damage_dealt = true;
            set_move(&mut state.side_one, PokemonIndex::P0, choice);
            set_move(&mut state.side_two, PokemonIndex::P0, Choices::TRICKROOM);
            let hit = run(&mut state, [boost(), boost()], [tackle(0), boost()]);
            state.apply_instructions(&hit[0].instruction_list);
            let taken = state.side_two.damage_dealt.damage;
            assert!(taken > 0);
            let mut unrecorded = state.clone();
            unrecorded.side_two.damage_dealt.damage = 0;
            let s1 = [third(SlotTarget::Foe(0)), boost()];
            let s2 = [foe_action, boost()];

            let mut expected = vec![Instruction::ChangeDamageDealtDamage(
                ChangeDamageDealtDamageInstruction {
                    side_ref: S2,
                    damage_change: -taken,
                },
            )];
            expected.extend(run(&mut unrecorded, s1, s2).remove(0).instruction_list);

            assert_eq!(
                expected,
                run(&mut state, s1, s2)[0].instruction_list,
                "{:?} {:?}",
                choice,
                foe_action
            );
        }
    }
}

#[test]
fn test_pivot_pause_keeps_the_damage_but_avalanche_ignores_the_replacement() {
    for (choice, replacement_hp) in [(Choices::FOCUSPUNCH, 100), (Choices::AVALANCHE, 52)] {
        let mut state = doubles_state([105, 95, 120, 110]);
        state.use_damage_dealt = true;
        set_move(&mut state.side_one, PokemonIndex::P0, choice);
        set_move(&mut state.side_two, PokemonIndex::P0, Choices::UTURN);
        let s1 = [third(SlotTarget::Foe(0)), boost()];
        let pivot = run(&mut state, s1, [third(SlotTarget::Foe(0)), boost()]);
        state.apply_instructions(&pivot[0].instruction_list);
        assert!(state.side_two.force_switch);

        let resumed = run(
            &mut state,
            [SlotChoice::NONE; 2],
            [
                slot(MoveChoice::Switch(PokemonIndex::P2), SlotTarget::None),
                SlotChoice::NONE,
            ],
        );

        let next = after(&state, &resumed[0]);
        assert_eq!(
            replacement_hp,
            next.side_two.pokemon[PokemonIndex::P2].hp,
            "{:?}",
            choice
        );
    }
}

#[test]
fn test_a_copied_dance_keeps_the_damage_the_dancer_dealt() {
    let mut state = doubles_state([120, 110, 105, 95]);
    state.use_damage_dealt = true;
    set_move(&mut state.side_one, PokemonIndex::P0, Choices::AVALANCHE);
    set_move(&mut state.side_two, PokemonIndex::P0, Choices::QUICKATTACK);
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::DANCER;
    let s1 = [third(SlotTarget::Foe(0)), boost()];

    let branches = run(&mut state, s1, [third(SlotTarget::Foe(0)), boost()]);

    let next = after(&state, &branches[0]);
    assert_eq!(2, next.side_two.attack_boost);
    assert_eq!(100 - 94, next.side_two.pokemon[PokemonIndex::P0].hp);
}
