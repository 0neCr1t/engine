#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_from_string, side_action_to_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::instruction::{DamageInstruction, Instruction, StateInstructions};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, LastUsedMove, PokemonIndex::*, PokemonMoveIndex::*,
    PokemonStatus, PokemonType, SideReference, State,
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
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(P1, state.side_two.slot_b.as_ref().unwrap().active_index);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(original, format!("{:?}", state));
    }
    branches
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
fn deals_typeless_damage_to_mirror_and_recoils_from_max_hp() {
    let mut state = battle();
    let slot = state.side_one.slot_b.as_mut().unwrap();
    slot.last_used_move = LastUsedMove::Move(M1);
    slot.accuracy_boost = -6;
    state.side_one.pokemon[P1].maxhp = 102;
    state.side_one.pokemon[P1].ability = Abilities::NORMALIZE;
    state.side_two.pokemon[P1].ability = Abilities::PRESSURE;
    let branches = run(&mut state, [PASS, STRUGGLE], [PASS, PASS]);
    let recoil = if cfg!(feature = "gen4") { 25 } else { 26 };
    assert_eq!(1, branches.len());
    assert!(branches[0].instruction_list.starts_with(&[
        Instruction::SwapSlots(A),
        Instruction::SwapSlots(B),
        damage(B, 22),
        damage(A, recoil),
        Instruction::SwapSlots(A),
        Instruction::SwapSlots(B)
    ]));
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(100, state.side_two.pokemon[P0].hp);
    assert_eq!(78, state.side_two.pokemon[P1].hp);
    assert_eq!(100 - recoil, state.side_one.pokemon[P1].hp);
    assert_eq!(0, state.side_one.pokemon[P1].moves[&M0].pp);
    assert_eq!(
        LastUsedMove::Move(M1),
        state.side_one.slot_b.as_ref().unwrap().last_used_move
    );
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
    let mut state = battle();
    state.side_two.pokemon[P0].replace_move(M0, Choices::PROTECT);
    state.side_two.pokemon[P0].moves[&M0].pp = 5;
    let protect = SlotChoice {
        choice: MoveChoice::Move(M0),
        target: SlotTarget::None,
    };
    let branches = run(&mut state, [STRUGGLE, PASS], [protect, PASS]);
    assert!(branches.iter().all(|branch| !branch
        .instruction_list
        .iter()
        .any(|i| matches!(i, Instruction::Damage(_)))));

    state.side_one.pokemon[P0].status = PokemonStatus::PARALYZE;
    let branches = run(&mut state, [STRUGGLE, PASS], [PASS, PASS]);
    assert_eq!(2, branches.len());
    let damage_by_branch: Vec<_> = branches
        .iter()
        .map(|branch| {
            branch
                .instruction_list
                .iter()
                .filter(|i| matches!(i, Instruction::Damage(_)))
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(damage_by_branch.contains(&vec![]));
    assert!(damage_by_branch.contains(&vec![damage(B, 22), damage(A, 25)]));
}

#[test]
fn resumes_struggle_after_a_pivot() {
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
    state.apply_instructions(&branches[0].instruction_list);
    assert!(state.side_one.slot_b.as_ref().unwrap().force_switch);
    let pending = state.side_two.slot_b.as_ref().unwrap();
    assert_eq!(Choices::STRUGGLE, pending.switch_out_move_second_saved_move);
    assert_eq!(SlotTarget::None, pending.saved_move_target);
    assert_eq!(100, state.side_two.pokemon[P1].hp);

    let mut reloaded = State::try_deserialize(&state.serialize()).unwrap();
    let resumed = run(&mut reloaded, [PASS, RESERVE], [PASS, PASS]);
    assert_eq!(1, resumed.len());
    reloaded.apply_instructions(&resumed[0].instruction_list);
    assert_eq!(P2, reloaded.side_one.slot_b.as_ref().unwrap().active_index);
    assert_eq!(78, reloaded.side_one.pokemon[P2].hp);
    assert_eq!(100, reloaded.side_one.pokemon[P1].hp);
    assert_eq!(75, reloaded.side_two.pokemon[P1].hp);
    assert_eq!(0, reloaded.side_two.pokemon[P1].moves[&M0].pp);
    let pending = reloaded.side_two.slot_b.as_ref().unwrap();
    assert_eq!(Choices::NONE, pending.switch_out_move_second_saved_move);
    assert_eq!(SlotTarget::None, pending.saved_move_target);
}
