#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_from_string, side_action_to_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeSideConditionInstruction, DamageInstruction,
    DecrementPPInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetLastUsedMoveInstruction, SetSecondMoveSwitchOutMoveInstruction, StateInstructions,
    SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, LastUsedMove, PokemonIndex::*, PokemonMoveIndex::*,
    PokemonSideCondition, PokemonStatus, PokemonType, SideReference, State,
};

const A: SideReference = SideReference::SideOne;
const B: SideReference = SideReference::SideTwo;
const PASS: SlotChoice = SlotChoice::NONE;
const STRUGGLE: SlotChoice = SlotChoice {
    choice: MoveChoice::Struggle,
    target: SlotTarget::None,
};
const RESERVE: SlotChoice = SlotChoice {
    choice: MoveChoice::Switch(P2),
    target: SlotTarget::None,
};

fn battle() -> State {
    let mut state = State::default();
    for (side, names) in [
        (
            &mut state.side_one,
            [PokemonName::EEVEE, PokemonName::PIKACHU],
        ),
        (
            &mut state.side_two,
            [PokemonName::GENGAR, PokemonName::HAUNTER],
        ),
    ] {
        side.slot_b = Some(ActiveSlot {
            active_index: P1,
            ..ActiveSlot::default()
        });
        for index in pokemon_index_iter() {
            side.pokemon[index].hp = 0;
        }
        for (index, name) in [P0, P1].iter().copied().zip(names.iter().copied()) {
            let mon = &mut side.pokemon[index];
            mon.id = name;
            mon.level = 50;
            mon.hp = 100;
            mon.replace_move(M0, Choices::TACKLE);
            mon.moves[&M0].pp = 0;
        }
    }
    for index in [P0, P1] {
        let ghost = &mut state.side_two.pokemon[index];
        ghost.types = (PokemonType::GHOST, PokemonType::POISON);
        ghost.base_types = ghost.types;
    }
    state.side_one.pokemon[P0].speed = 130;
    state.side_one.pokemon[P1].speed = 110;
    state.side_two.pokemon[P0].speed = 90;
    state.side_two.pokemon[P1].speed = 80;
    state.use_last_used_move = true;
    state
}

fn run(state: &mut State, a: SideAction, b: SideAction) -> Vec<StateInstructions> {
    let original = format!("{:?}", state);
    let branches = generate_instructions_from_side_actions(state, &a, &b, false);
    assert_eq!(original, format!("{:?}", state));
    let mass = branches.iter().map(|branch| branch.percentage).sum::<f32>();
    assert!((mass - 100.0).abs() < 1e-3, "{}", mass);
    for branch in &branches {
        for side in [A, B] {
            let swaps = branch
                .instruction_list
                .iter()
                .filter(|instruction| **instruction == Instruction::SwapSlots(side))
                .count();
            assert_eq!(0, swaps % 2, "{branch:?}");
        }
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(P1, state.side_two.slot_b.as_ref().unwrap().active_index);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(original, format!("{:?}", state));
    }
    branches
}

fn assert_effects(branch: &StateInstructions, percentage: f32, expected: &[Instruction]) {
    assert_eq!(percentage, branch.percentage);
    let effects: Vec<_> = branch
        .instruction_list
        .iter()
        .filter(|instruction| !matches!(instruction, Instruction::SwapSlots(_)))
        .cloned()
        .collect();
    assert_eq!(expected, effects);
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

#[test]
fn opts_and_codec_respect_switches_and_recharge() {
    let mut state = battle();
    let opts = get_all_side_options(&state).0;
    assert_eq!(vec![[STRUGGLE, STRUGGLE]], opts);
    assert_eq!(
        "struggle;struggle",
        side_action_to_string(&opts[0], &state.side_one)
    );
    assert_eq!(
        Ok(opts[0]),
        side_action_from_string("STRUGGLE;struggle", &state.side_one)
    );
    for text in [
        "struggle,0;struggle",
        "struggle,-2;struggle",
        "struggle-mega;struggle",
        "struggle-tera;struggle",
    ] {
        assert!(
            side_action_from_string(text, &state.side_one).is_err(),
            "{}",
            text
        );
    }

    state.side_one.pokemon[P2].hp = 100;
    assert_eq!(
        vec![[RESERVE, STRUGGLE], [STRUGGLE, RESERVE]],
        get_all_side_options(&state).0
    );
    state.side_one.pokemon[P1].moves[&M0].pp = 5;
    assert!(get_all_side_options(&state)
        .0
        .iter()
        .all(|action| action[0] == RESERVE));
    state.side_one.force_trapped = true;
    assert!(root_get_all_side_options(&state)
        .0
        .iter()
        .all(|action| action[0] == STRUGGLE));

    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    assert!(root_get_all_side_options(&state)
        .0
        .iter()
        .all(|action| action[0] == PASS));
    state.side_one.pokemon[P2].hp = 0;
    state.side_one.pokemon[P0].hp = 0;
    assert!(side_action_from_string("struggle;none", &state.side_one).is_err());
    assert!(get_all_side_options(&state)
        .0
        .iter()
        .all(|action| action[0] == PASS));
}

#[test]
fn disabled_or_locked_moves_allow_struggle() {
    let mut state = battle();
    let side = &mut state.side_one;
    side.pokemon[P0].replace_move(M0, Choices::PROTECT);
    side.pokemon[P0].moves[&M0].pp = 5;
    side.pokemon[P0].item = Items::ASSAULTVEST;
    assert_eq!(vec![[STRUGGLE, STRUGGLE]], get_all_side_options(&state).0);

    state.side_one.pokemon[P0].item = Items::NONE;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    assert_eq!(vec![[STRUGGLE, STRUGGLE]], get_all_side_options(&state).0);

    state
        .side_one
        .volatile_statuses
        .remove(&PokemonVolatileStatus::TAUNT);
    state.side_one.pokemon[P0].item = Items::CHOICEBAND;
    state.side_one.pokemon[P0].moves[&M0].disabled = true;
    assert_eq!(vec![[STRUGGLE, STRUGGLE]], get_all_side_options(&state).0);
    let branches = run(&mut state, [STRUGGLE, PASS], [PASS, PASS]);
    for branch in &branches {
        assert!(!branch.instruction_list.iter().any(|instruction| {
            matches!(
                instruction,
                Instruction::DisableMove(_)
                    | Instruction::DecrementPP(_)
                    | Instruction::SetLastUsedMove(_)
            )
        }));
    }

    state.side_one.pokemon[P0].item = Items::NONE;
    state.side_one.pokemon[P0].moves[&M0].disabled = false;
    state.side_one.pokemon[P0].replace_move(M1, Choices::TACKLE);
    state.side_one.pokemon[P0].moves[&M1].pp = 0;
    state.side_one.last_used_move = LastUsedMove::Move(M1);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::ENCORE);
    assert_eq!(vec![[STRUGGLE, STRUGGLE]], get_all_side_options(&state).0);
    let branches = run(&mut state, [STRUGGLE, PASS], [PASS, PASS]);
    assert!(branches
        .iter()
        .all(|branch| branch.instruction_list.contains(&damage(B, 22))));
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(LastUsedMove::Move(M1), state.side_one.last_used_move);
    assert_eq!(5, state.side_one.pokemon[P0].moves[&M0].pp);
    assert_eq!(0, state.side_one.pokemon[P0].moves[&M1].pp);
}

#[test]
fn deals_typeless_damage_to_either_foe_and_recoils_from_max_hp() {
    // Showdown 7aa073f data/moves.ts:18218–18238 and sim/battle.ts:2497,2554.
    // Recoil rounding: sim/battle-actions.ts:1441 and data/mods/gen4/scripts.ts:181.
    let mut state = battle();
    let slot = state.side_one.slot_b.as_mut().unwrap();
    slot.last_used_move = LastUsedMove::Move(M1);
    slot.accuracy_boost = -6;
    state.side_one.pokemon[P1].maxhp = 102;
    state.side_one.pokemon[P1].ability = Abilities::NORMALIZE;
    state.side_two.pokemon[P1].ability = Abilities::PRESSURE;
    let branches = run(&mut state, [PASS, STRUGGLE], [PASS, PASS]);
    let recoil = if cfg!(feature = "gen4") { 25 } else { 26 };
    assert_eq!(2, branches.len());
    for (branch, (left_hp, right_hp)) in branches.iter().zip([(78, 100), (100, 78)]) {
        assert_effects(branch, 50.0, &[damage(B, 22), damage(A, recoil)]);
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(left_hp, state.side_two.pokemon[P0].hp);
        assert_eq!(right_hp, state.side_two.pokemon[P1].hp);
        assert_eq!(100, state.side_one.pokemon[P0].hp);
        assert_eq!(100 - recoil, state.side_one.pokemon[P1].hp);
        assert_eq!(0, state.side_one.pokemon[P1].moves[&M0].pp);
        assert_eq!(
            LastUsedMove::Move(M1),
            state.side_one.slot_b.as_ref().unwrap().last_used_move
        );
        state.reverse_instructions(&branch.instruction_list);
    }
}

#[test]
fn retargets_and_caps_recoil_at_remaining_hp() {
    let mut state = battle();
    state.side_two.pokemon[P1].hp = 0;
    state.side_two.pokemon[P0].ability = Abilities::WONDERGUARD;
    state.side_one.pokemon[P1].hp = 9;
    let branches = run(&mut state, [PASS, STRUGGLE], [PASS, PASS]);
    assert_eq!(1, branches.len());
    assert_eq!(
        vec![
            Instruction::SwapSlots(A),
            damage(B, 22),
            damage(A, 9),
            Instruction::SwapSlots(A)
        ],
        branches[0].instruction_list
    );
}

#[test]
fn protect_and_full_paralysis_prevent_recoil() {
    // Showdown 7aa073f data/moves.ts:13966–13999,18218–18238 and sim/battle-actions.ts:1044.
    // Full paralysis: data/conditions.ts:41 and data/mods/champions/conditions.ts:5.
    let mut state = battle();
    state.side_two.pokemon[P0].replace_move(M0, Choices::PROTECT);
    state.side_two.pokemon[P0].moves[&M0].pp = 5;
    let protect = SlotChoice {
        choice: MoveChoice::Move(M0),
        target: SlotTarget::None,
    };
    let branches = run(&mut state, [STRUGGLE, PASS], [protect, PASS]);
    assert_eq!(2, branches.len());
    for (branch, hit) in branches.iter().zip([false, true]) {
        let mut effects = vec![
            Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                side_ref: B,
                last_used_move: LastUsedMove::Move(M0),
                previous_last_used_move: LastUsedMove::None,
            }),
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: B,
                move_index: M0,
                amount: 1,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
        ];
        if hit {
            effects.extend([damage(B, 22), damage(A, 25)]);
        }
        effects.extend([
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: B,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: B,
                side_condition: PokemonSideCondition::Protect,
                amount: 1,
            }),
        ]);
        assert_effects(branch, 50.0, &effects);
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(100, state.side_two.pokemon[P0].hp);
        assert_eq!(if hit { 78 } else { 100 }, state.side_two.pokemon[P1].hp);
        assert_eq!(if hit { 75 } else { 100 }, state.side_one.pokemon[P0].hp);
        state.reverse_instructions(&branch.instruction_list);
    }

    state.side_one.pokemon[P0].status = PokemonStatus::PARALYZE;
    let branches = run(&mut state, [STRUGGLE, PASS], [PASS, PASS]);
    let full_paralysis = if cfg!(feature = "champions") {
        12.5
    } else {
        25.0
    };
    assert_eq!(3, branches.len());
    assert_effects(&branches[0], full_paralysis, &[]);
    for (branch, (left_hp, right_hp)) in branches[1..].iter().zip([(78, 100), (100, 78)]) {
        assert_effects(
            branch,
            (100.0 - full_paralysis) / 2.0,
            &[damage(B, 22), damage(A, 25)],
        );
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(left_hp, state.side_two.pokemon[P0].hp);
        assert_eq!(right_hp, state.side_two.pokemon[P1].hp);
        assert_eq!(75, state.side_one.pokemon[P0].hp);
        state.reverse_instructions(&branch.instruction_list);
    }
}

#[test]
fn resumes_struggle_after_a_pivot() {
    // Showdown 7aa073f sim/battle.ts:2954 and 2497–2554.
    // Restarting the queue after U-turn leaves Struggle's random target to resolve.
    let mut state = battle();
    state.side_one.pokemon[P2].id = PokemonName::BLASTOISE;
    state.side_one.pokemon[P2].hp = 100;
    state.side_one.pokemon[P1].speed = 150;
    state.side_one.pokemon[P1].replace_move(M0, Choices::UTURN);
    state.side_one.pokemon[P1].moves[&M0].pp = 5;
    let pivot = SlotChoice {
        choice: MoveChoice::Move(M0),
        target: SlotTarget::Foe(0),
    };
    let branches = run(&mut state, [PASS, pivot], [PASS, STRUGGLE]);
    assert_eq!(1, branches.len());
    assert_effects(
        &branches[0],
        100.0,
        &[
            Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                side_ref: A,
                last_used_move: LastUsedMove::Move(M0),
                previous_last_used_move: LastUsedMove::None,
            }),
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: A,
                move_index: M0,
                amount: 1,
            }),
            damage(B, 7),
            Instruction::ToggleSideOneForceSwitch,
            Instruction::SetSideTwoMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction {
                previous_choice: Choices::NONE,
                new_choice: Choices::STRUGGLE,
            }),
        ],
    );
    state.apply_instructions(&branches[0].instruction_list);
    assert!(state.side_one.slot_b.as_ref().unwrap().force_switch);
    let pending = state.side_two.slot_b.as_ref().unwrap();
    assert_eq!(Choices::STRUGGLE, pending.switch_out_move_second_saved_move);
    assert_eq!(SlotTarget::None, pending.saved_move_target);
    assert_eq!(100, state.side_two.pokemon[P1].hp);

    let mut reloaded = State::try_deserialize(&state.serialize()).unwrap();
    let resumed = run(&mut reloaded, [PASS, RESERVE], [PASS, PASS]);
    assert_eq!(2, resumed.len());
    for (branch, (lead_hp, reserve_hp)) in resumed.iter().zip([(78, 100), (100, 78)]) {
        assert_effects(
            branch,
            50.0,
            &[
                Instruction::SetSideTwoMoveSecondSwitchOutMove(
                    SetSecondMoveSwitchOutMoveInstruction {
                        previous_choice: Choices::STRUGGLE,
                        new_choice: Choices::NONE,
                    },
                ),
                Instruction::ToggleSideOneForceSwitch,
                Instruction::Switch(SwitchInstruction {
                    side_ref: A,
                    previous_index: P1,
                    next_index: P2,
                }),
                damage(A, 22),
                damage(B, 25),
            ],
        );
        reloaded.apply_instructions(&branch.instruction_list);
        assert_eq!(P2, reloaded.side_one.slot_b.as_ref().unwrap().active_index);
        assert_eq!(lead_hp, reloaded.side_one.pokemon[P0].hp);
        assert_eq!(reserve_hp, reloaded.side_one.pokemon[P2].hp);
        assert_eq!(100, reloaded.side_one.pokemon[P1].hp);
        assert_eq!(75, reloaded.side_two.pokemon[P1].hp);
        assert_eq!(0, reloaded.side_two.pokemon[P1].moves[&M0].pp);
        let pending = reloaded.side_two.slot_b.as_ref().unwrap();
        assert_eq!(Choices::NONE, pending.switch_out_move_second_saved_move);
        assert_eq!(SlotTarget::None, pending.saved_move_target);
        reloaded.reverse_instructions(&branch.instruction_list);
    }
}
